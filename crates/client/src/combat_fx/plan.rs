//! `planFor`: every fight and move of some events on one clock.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

use legatum_core::Event;
use legatum_core::data::{BUILT_IN_SIEGE_ERA, is_aircraft, siege_tier, unit_class, unit_era_tier};
use legatum_core::events::{Attacker, Defender};
use legatum_core::hex::Hex;
use legatum_core::types::{CityId, PlayerId, UnitClass, UnitId, UnitKind};
use legatum_core::view::{CityView, PlayerView, UnitView};

use super::air::{
    INTERCEPT_APPROACH_MS, INTERCEPT_EXCHANGE_MS, INTERCEPT_GAP_MS, intercept_end,
    interception_hex, is_interception, rival_strike_craft,
};
use super::{
    Breach, CAPTURE_MS, Capture, Clash, CombatPlan, DEATH_MS, Death, Fallen, HEX_SIZE, HpKey,
    HpTrack, Intercept, LOOT_MS, Loot, Pt, Shot, ShotKind, Step, attacker_unit, rnd, world,
};

// Short volleys stay 150 to 300 ms apart.
const STAGGER_MS: f64 = 190.0;
const STAGGER_CAP_MS: f64 = 1100.0;
const VOLLEY_TAIL_MS: f64 = 220.0;
const STEP_MS: f64 = 280.0;
const MOVE_BUDGET_MS: f64 = 1400.0;
const TAIL_MS: f64 = 500.0;

/// The events a fight is made of (`FOUGHT`); everything else, moves aside, is only looked up.
pub(super) fn fought(e: &Event) -> bool {
    matches!(
        e,
        Event::Battle { .. }
            | Event::UnitDestroyed { .. }
            | Event::CityCaptured { .. }
            | Event::CityLiberated { .. }
            | Event::CityRazed { .. }
            | Event::CityLooted { .. }
    )
}

/// The siege gear a Siege unit shows on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SiegeProp {
    Catapult,
    Trebuchet,
    Bombard,
    Ladders,
    SiegeTower,
}

/// `siegePropFor`: which gear `unit` has beside it, if any.
fn siege_prop_for(view: &PlayerView, unit: &UnitView) -> Option<SiegeProp> {
    if !unit.military || !unit.siege {
        return None;
    }
    let tier = if unit.owner == view.me {
        siege_tier(&view.research.known.iter().copied().collect())
    } else {
        match era_of(view, unit.owner) {
            4.. => 3,
            3 => 2,
            _ => 1,
        }
    };
    let era = unit_era_tier(unit.kind);
    if tier == 0 || era >= BUILT_IN_SIEGE_ERA {
        return None;
    }
    if unit_class(unit.kind) == Some(UnitClass::Ranged) {
        return Some(match era {
            0 | 1 => SiegeProp::Catapult,
            2 if tier == 1 => SiegeProp::Catapult,
            2 => SiegeProp::Trebuchet,
            _ => SiegeProp::Bombard,
        });
    }
    Some(if era <= 2 && tier >= 2 {
        SiegeProp::SiegeTower
    } else {
        SiegeProp::Ladders
    })
}

fn era_of(view: &PlayerView, player: PlayerId) -> u8 {
    view.players
        .iter()
        .find(|p| p.id == player)
        .map_or(1, |p| p.era)
}

/// A city's walls fire by its owner's era (0-based): arrows, then bolts, cannon and shells.
fn city_shot_kind(era: u8) -> ShotKind {
    match era {
        0 | 1 => ShotKind::Arrows,
        2 => ShotKind::Bolts,
        3 => ShotKind::Ball,
        _ => ShotKind::Shell,
    }
}

/// What a unit fires. A siege engine's crew throws stones or shot at a city.
fn shot_kind_for(kind: UnitKind, era: u8, siege: Option<SiegeProp>, at_city: bool) -> ShotKind {
    use UnitKind as K;
    if at_city && let Some(gear) = siege {
        return if gear == SiegeProp::Bombard {
            ShotKind::Ball
        } else {
            ShotKind::Stone
        };
    }
    match kind {
        K::Archer | K::CompositeArcher | K::Cataphract => ShotKind::Arrows,
        K::Crossbowman => ShotKind::Bolts,
        K::Arquebusier => ShotKind::Shot,
        K::FieldCannon => ShotKind::Ball,
        K::Howitzer | K::Artillery => ShotKind::Shell,
        K::RocketArtillery => ShotKind::Rocket,
        K::CombatDrone => ShotKind::Drone,
        k if is_aircraft(k) => ShotKind::Bombs,
        _ => city_shot_kind(era),
    }
}

/// `k` when it is an aircraft, else `fallback`.
fn as_craft(k: Option<UnitKind>, fallback: impl FnOnce() -> UnitKind) -> UnitKind {
    k.filter(|&k| is_aircraft(k)).unwrap_or_else(fallback)
}

fn later(ts: impl IntoIterator<Item = f64>, floor: f64) -> f64 {
    ts.into_iter().fold(floor, f64::max)
}

/// When each hex's first blow lands.
fn first_at(delays: &mut BTreeMap<Hex, f64>, h: Hex, t: f64) {
    delays.entry(h).and_modify(|d| *d = d.min(t)).or_insert(t);
}

struct Moved {
    unit: UnitId,
    from: Hex,
    to: Hex,
    round: usize,
}

pub(super) fn plan_for(
    events: &[&Event],
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> CombatPlan {
    // A bombarding hit (rules 141) does no health damage but lands: show its impact like a hit.
    let bombarded = |at: Hex| {
        events.iter().any(|x| match x {
            Event::CityBombarded { at: a, .. }
            | Event::CityRazed {
                at: a,
                bombed: true,
                ..
            }
            | Event::BarbarianCampCleared {
                at: a,
                bombed: true,
                ..
            } => *a == at,
            _ => false,
        })
    };
    let mut units: HashMap<UnitId, &UnitView> = HashMap::new();
    let mut cities: HashMap<CityId, &CityView> = HashMap::new();
    let mut craft_of: HashMap<UnitId, UnitKind> = HashMap::new();
    // The view from before the turn first, so the new one wins.
    for v in before.into_iter().chain([after]) {
        units.extend(v.units.iter().map(|u| (u.id, u)));
        cities.extend(v.cities.iter().map(|c| (c.id, c)));
        craft_of.extend(v.aircraft.iter().map(|a| (a.id, a.kind)));
    }
    let old_unit = |id: UnitId| before.and_then(|b| b.units.iter().find(|u| u.id == id));
    let old_city = |id: CityId| before.and_then(|b| b.cities.iter().find(|c| c.id == id));
    let new_city = |id: CityId| after.cities.iter().find(|c| c.id == id);
    let city_at = |h: Hex| {
        after
            .cities
            .iter()
            .find(|c| c.pos == h)
            .or_else(|| before.and_then(|b| b.cities.iter().find(|c| c.pos == h)))
    };
    let era0 = |player: PlayerId| era_of(after, player).max(1) - 1;

    // Movement rounds: every unit takes at most one step per round, so a unit stepping again opens the next round.
    let mut steps: Vec<Moved> = Vec::new();
    let mut battle_round: HashMap<usize, usize> = HashMap::new();
    let mut round = 0;
    let mut moved: HashSet<UnitId> = HashSet::new();
    for (i, e) in events.iter().enumerate() {
        match e {
            Event::UnitMoved { unit, from, to, .. } => {
                if moved.contains(unit) {
                    round += 1;
                    moved.clear();
                }
                moved.insert(*unit);
                steps.push(Moved {
                    unit: *unit,
                    from: *from,
                    to: *to,
                    round,
                });
            }
            Event::Battle { ranged: false, .. } if !is_interception(e) => {
                battle_round.insert(i, round);
            }
            _ => {}
        }
    }
    let rounds = steps.last().map_or(0, |s| s.round + 1);

    // The ranged phase: every shot in the order it resolved, staggered so a volley reads as a volley.
    let mut plan = CombatPlan::default();
    let shot_count = events
        .iter()
        .filter(|e| matches!(e, Event::Battle { ranged: true, .. }))
        .count();
    // At very high counts the 60 ms floor takes precedence over the 1.1 s target span.
    let shot_gap = if shot_count <= 6 {
        STAGGER_MS
    } else {
        STAGGER_MS
            .min(STAGGER_CAP_MS / (shot_count - 1) as f64)
            .max(60.0)
    };
    // Let the last visible dogfight finish before the bombing pass (web combatFx.ts).
    let air_clear = events
        .iter()
        .filter(|e| is_interception(e))
        .enumerate()
        .filter_map(|(i, e)| {
            matches!(
                e,
                Event::Battle {
                    meeting: true,
                    damage_to_defender: 1..,
                    ..
                }
            )
            .then_some(i as f64 * INTERCEPT_GAP_MS + INTERCEPT_APPROACH_MS + INTERCEPT_EXCHANGE_MS)
        })
        .last()
        .unwrap_or_default();
    // When each battle lands, by event.
    let mut impact: BTreeMap<usize, f64> = BTreeMap::new();
    for (i, e) in events.iter().enumerate() {
        let Event::Battle {
            attacker,
            attacker_owner,
            defender,
            at,
            attacker_at,
            damage_to_defender,
            ranged: true,
            air_strike,
            ..
        } = e
        else {
            continue;
        };
        let id = attacker_unit(attacker);
        let city = match attacker {
            Attacker::City { city } => cities.get(city).copied(),
            Attacker::Unit(_) => None,
        };
        let shooter = id.and_then(|id| units.get(&id).copied());
        let from_hex = attacker_at
            .or(shooter.map(|u| u.pos))
            .or(city.map(|c| c.pos));
        let at_city =
            matches!(defender, Defender::City { .. }) || after.cities.iter().any(|c| c.pos == *at);
        let kind = if let Some(c) = city {
            city_shot_kind(era0(c.owner))
        } else if id.is_some_and(|id| craft_of.contains_key(&id)) || *air_strike {
            ShotKind::Bombs
        } else if let Some(u) = shooter {
            shot_kind_for(
                u.kind,
                unit_era_tier(u.kind),
                siege_prop_for(before.unwrap_or(after), u),
                at_city,
            )
        } else {
            city_shot_kind(era0(*attacker_owner))
        };
        let seed = 1 + i as i64 * 31 + id.map_or(0, |u| u.0 as i64) * 7;
        let flight = kind.flight_ms() * (1.0 + rnd(seed, 2) * 0.08);
        // An air strike's aircraft crosses the map for half its pass before it is over the target and releases.
        let launch = plan.shots.len() as f64 * shot_gap
            + if shot_count <= 6 {
                rnd(seed, 1) * 40.0
            } else {
                0.0
            }
            + if kind == ShotKind::Bombs {
                air_clear + flight * 1.3
            } else {
                0.0
            };
        let to = world(*at);
        // An unseen shooter's fire still lands, from a little way off.
        let mut from =
            from_hex.map_or(Pt::new(to.x - HEX_SIZE * 1.4, to.y - HEX_SIZE * 0.6), world);
        if city.is_some() && from_hex.is_some() {
            // A city fires from its wall on the side facing its target.
            let d = from.dist(to);
            let d = if d == 0.0 { 1.0 } else { d };
            from = Pt::new(
                from.x + (to.x - from.x) / d * HEX_SIZE * 0.55,
                from.y + (to.y - from.y) / d * HEX_SIZE * 0.55,
            );
        }
        plan.shots.push(Shot {
            kind,
            from,
            to,
            launch,
            flight,
            hit: *damage_to_defender > 0 || bombarded(*at),
            city: city.is_some(),
            at_city,
            target: match defender {
                Defender::Unit { unit, .. } => Some(*unit),
                Defender::City { .. } => None,
            },
            shooter: if city.is_some() { None } else { id },
            craft: (kind == ShotKind::Bombs).then(|| {
                as_craft(id.and_then(|id| craft_of.get(&id).copied()), || {
                    rival_strike_craft(*attacker_owner, *attacker_at, false, before, after)
                })
            }),
            seed,
        });
        impact.insert(i, launch + flight);
        first_at(&mut plan.cue_delay, *at, launch + flight);
    }

    // Interceptions fly in the same ranged phase, one after another so each exchange reads on its own.
    let mut in_air: HashSet<UnitId> = HashSet::new();
    let team: HashSet<PlayerId> = after
        .players
        .iter()
        .filter(|p| p.team == after.team)
        .map(|p| p.id)
        .collect();
    for (i, e) in events.iter().enumerate() {
        let Event::Battle {
            attacker,
            attacker_owner,
            defender:
                Defender::Unit {
                    unit,
                    owner,
                    unit_kind,
                },
            at,
            attacker_at,
            damage_to_attacker,
            damage_to_defender,
            attacker_hp_after,
            defender_hp_after,
            meeting,
            ..
        } = e
        else {
            continue;
        };
        let Some(meet_hex) = interception_hex(e) else {
            continue;
        };
        let striker = attacker_unit(attacker);
        let (meet, base) = (world(meet_hex), world(*at));
        // A city's Air Defence fights in a Jet Fighter's place and takes no damage.
        let air_defence = !*meeting
            && *unit_kind == UnitKind::JetFighter
            && *damage_to_defender == 0
            && city_at(*at).is_some_and(|c| c.has_air_defence);
        // An unseen base: the striker comes in from a little way off, on the side away from the Fighter's base.
        let striker_from = attacker_at
            .map(world)
            .filter(|p| p.dist(meet) >= HEX_SIZE)
            .unwrap_or_else(|| {
                let (ax, ay) = (meet.x - base.x, meet.y - base.y);
                let len = ax.hypot(ay);
                if len > 1.0 {
                    Pt::new(
                        meet.x + ax / len * HEX_SIZE * 4.0,
                        meet.y + ay / len * HEX_SIZE * 4.0,
                    )
                } else {
                    Pt::new(meet.x - HEX_SIZE * 3.6, meet.y - HEX_SIZE * 1.4)
                }
            });
        let dogfight = *meeting && *damage_to_defender > 0;
        let t0 = plan.intercepts.len() as f64 * INTERCEPT_GAP_MS;
        let t_meet = t0 + INTERCEPT_APPROACH_MS;
        plan.intercepts.push(Intercept {
            striker: as_craft(striker.and_then(|id| craft_of.get(&id).copied()), || {
                rival_strike_craft(*attacker_owner, *attacker_at, dogfight, before, after)
            }),
            fighter: (!air_defence).then(|| as_craft(Some(*unit_kind), || UnitKind::Fighter)),
            striker_from,
            base,
            meet,
            meet_hex,
            t0,
            t_meet,
            t_out: t_meet + INTERCEPT_EXCHANGE_MS,
            striker_hit: *damage_to_attacker > 0,
            fighter_hit: *damage_to_defender > 0,
            dogfight,
            striker_down: *attacker_hp_after <= 0,
            fighter_down: !air_defence && *defender_hp_after <= 0,
            striker_mine: team.contains(attacker_owner),
            fighter_mine: team.contains(owner),
            seed: 5 + i as i64 * 23,
        });
        in_air.extend(striker);
        in_air.insert(*unit);
        first_at(
            &mut plan.cue_delay,
            meet_hex,
            t_meet + INTERCEPT_EXCHANGE_MS,
        );
    }
    let volley = later(
        plan.shots
            .iter()
            .map(|s| s.launch + s.flight + VOLLEY_TAIL_MS)
            .chain(plan.intercepts.iter().map(|x| x.t_out + VOLLEY_TAIL_MS)),
        0.0,
    );
    let step_ms = if rounds > 0 {
        STEP_MS.min(MOVE_BUDGET_MS / rounds as f64)
    } else {
        STEP_MS
    };
    plan.volley = volley;
    plan.step_ms = step_ms;

    for s in &steps {
        let t0 = volley + s.round as f64 * step_ms;
        let (from, to) = (world(s.from), world(s.to));
        let list = plan.moves.entry(s.unit).or_default();
        // The next round's step continues the glide; a round spent waiting ends it.
        match list.last_mut() {
            Some(last) if (last.t1 - (t0 - step_ms * 0.06)).abs() < 1.0 && last.to() == from => {
                last.path.push(to);
                last.t1 = t0 + step_ms * 0.94;
            }
            _ => list.push(Step {
                t0,
                t1: t0 + step_ms * 0.94,
                path: vec![from, to],
            }),
        }
    }

    // Melee: the clash lands mid-step of its round.
    for (i, e) in events.iter().enumerate() {
        let (
            Some(&round),
            Event::Battle {
                attacker,
                defender,
                at,
                attacker_at,
                damage_to_attacker,
                damage_to_defender,
                ..
            },
        ) = (battle_round.get(&i), e)
        else {
            continue;
        };
        let id = attacker_unit(attacker);
        let a = id.and_then(|id| units.get(&id).copied());
        let t = volley + round as f64 * step_ms + step_ms * 0.5;
        let stepped_in = steps
            .iter()
            .any(|s| Some(s.unit) == id && s.round == round && s.to == *at);
        let from_hex = attacker_at.or(a.map(|u| u.pos));
        let to = world(*at);
        plan.clashes.push(Clash {
            attacker: id,
            defender: match defender {
                Defender::Unit { unit, .. } => Some(*unit),
                Defender::City { .. } => None,
            },
            from: from_hex.map_or(Pt::new(to.x - HEX_SIZE * 1.5, to.y), world),
            to,
            t,
            lunge: !stepped_in,
            mounted: a.is_some_and(|u| unit_class(u.kind) == Some(UnitClass::Mounted)),
            guns: a.is_some_and(|u| unit_era_tier(u.kind) >= 3),
            rifles: a.is_some_and(|u| unit_era_tier(u.kind) >= 4),
            armour: a.is_some_and(|u| {
                matches!(
                    u.kind,
                    UnitKind::EarlyTank
                        | UnitKind::Tank
                        | UnitKind::MainBattleTank
                        | UnitKind::AutonomousArmour
                )
            }),
            at_city: matches!(defender, Defender::City { .. }),
            hit: *damage_to_defender > 0 || *damage_to_attacker > 0,
            seed: 7 + i as i64 * 13,
            step_ms,
        });
        impact.insert(i, t);
        first_at(&mut plan.cue_delay, *at, t);
        if let Some(h) = from_hex
            && *damage_to_attacker > 0
        {
            first_at(&mut plan.cue_delay, h, t);
        }
    }

    // HP bars: the value before the turn, then each blow's result as it lands.
    let mut blow = |key: HpKey, start: Option<i32>, t: f64, value: i32| {
        let track = match (plan.hp.entry(key), start) {
            (Entry::Occupied(track), _) => track.into_mut(),
            (Entry::Vacant(slot), Some(start)) => slot.insert(HpTrack {
                start,
                blows: Vec::new(),
            }),
            (Entry::Vacant(_), None) => return,
        };
        track.blows.push((t, value));
    };
    let mut city_hits: Vec<(f64, usize)> = Vec::new();
    for (&i, &t) in &impact {
        let Event::Battle {
            attacker,
            defender,
            attacker_hp_after,
            defender_hp_after,
            ranged,
            ..
        } = events[i]
        else {
            continue;
        };
        match defender {
            Defender::Unit { unit, .. } => blow(
                HpKey::Unit(*unit),
                old_unit(*unit).map(|u| u.hp),
                t,
                *defender_hp_after,
            ),
            Defender::City { city, .. } => {
                blow(
                    HpKey::City(*city),
                    old_city(*city).map(|c| c.hp),
                    t,
                    *defender_hp_after,
                );
                city_hits.push((t, i));
            }
        }
        if let Some(a) = attacker_unit(attacker)
            && !*ranged
        {
            blow(
                HpKey::Unit(a),
                old_unit(a).map(|u| u.hp),
                t,
                *attacker_hp_after,
            );
        }
    }
    // Projectiles can overtake one another: accumulate Walls loss in displayed impact order.
    city_hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let tile_seen = |h: Hex| {
        let (c, r) = h.to_offset();
        c >= 0
            && r >= 0
            && c < after.width
            && after
                .tiles
                .get((r * after.width + c) as usize)
                .is_some_and(|t| t.visible)
    };
    let mut walls_left: HashMap<CityId, i32> = HashMap::new();
    for (t, i) in city_hits {
        let Event::Battle {
            defender: Defender::City { city, .. },
            at,
            damage_to_defender,
            ..
        } = events[i]
        else {
            continue;
        };
        let Some(old) = old_city(*city).filter(|c| c.visible && c.walls_hp > 0) else {
            continue;
        };
        if !new_city(*city).is_some_and(|c| c.visible) || !tile_seen(*at) {
            continue;
        }
        let left = walls_left.get(city).copied().unwrap_or(old.walls_hp);
        // Core reports the actual Walls loss + HP loss + carried damage, so Walls consume this first.
        let next = (left - damage_to_defender).max(0);
        plan.wall_max.insert(*city, old.walls_max_hp);
        blow(HpKey::Walls(*city), Some(old.walls_hp), t, next);
        walls_left.insert(*city, next);
        if left > 0
            && next == 0
            && events
                .iter()
                .any(|x| matches!(x, Event::WallsBreached { city: c, .. } if c == city))
        {
            plan.breaches.push(Breach {
                city: *city,
                at: world(*at),
                t,
            });
        }
    }
    for track in plan.hp.values_mut() {
        track.blows.sort_by(|a, b| a.0.total_cmp(&b.0));
    }

    // Losses: a unit falls when the blow that killed it lands.
    let end_moves = volley + rounds as f64 * step_ms;
    for (i, e) in events.iter().enumerate() {
        let Event::UnitDestroyed {
            unit,
            owner,
            unit_kind,
            at,
            ..
        } = e
        else {
            continue;
        };
        // An aircraft shot down in the air falls in its interception, not as a figure toppling at its base.
        if in_air.contains(unit) {
            continue;
        }
        let killed_by = events[..i].iter().rposition(|b| {
            matches!(b, Event::Battle { attacker, defender, .. }
                if matches!(defender, Defender::Unit { unit: d, .. } if d == unit) || attacker_unit(attacker) == Some(*unit))
        });
        let seen = old_unit(*unit);
        let t = match killed_by.and_then(|j| impact.get(&j)) {
            Some(&t) => t,
            // No blow it fell to (caught in a city that fell): it still falls, after the moves, so no loss passes
            // silently (#2097). An aircraft lost in its hangar is not a figure on the map.
            None if seen.is_none() || craft_of.contains_key(unit) || is_aircraft(*unit_kind) => {
                continue;
            }
            None => volley.max(end_moves),
        };
        plan.deaths.push(Death {
            unit: match seen {
                Some(u) => Fallen {
                    id: u.id,
                    owner: u.owner,
                    kind: u.kind,
                    pos: u.pos,
                    military: u.military,
                },
                None => Fallen {
                    id: *unit,
                    owner: *owner,
                    kind: *unit_kind,
                    pos: *at,
                    military: true,
                },
            },
            t: t + 60.0,
            seed: 3 + i as i64 * 17,
        });
        first_at(&mut plan.cue_delay, *at, t + 60.0);
    }

    // Captures: when the taker's unit arrives in the city (else at the end of the moves).
    for e in events {
        // A freed city flies its owner's flag when the liberator's unit walks in.
        let mover = match e {
            Event::CityLiberated { by, .. } => *by,
            _ => None,
        };
        let (city, taker, pos, razed, ordered) = match e {
            Event::CityLiberated { city, to, at, .. } => (*city, *to, Some(*at), false, false),
            Event::CityCaptured { city, to, .. } => {
                (*city, *to, cities.get(city).map(|c| c.pos), false, false)
            }
            Event::CityRazed {
                city,
                by,
                at,
                ordered,
                ..
            } => (*city, *by, Some(*at), true, *ordered),
            _ => continue,
        };
        let Some(pos) = pos else { continue };
        let arrive = steps
            .iter()
            .filter(|s| {
                s.to == pos
                    && units
                        .get(&s.unit)
                        .is_some_and(|u| u.owner == mover.unwrap_or(taker))
            })
            .map(|s| volley + s.round as f64 * step_ms + step_ms * 0.94)
            .reduce(f64::min);
        plan.captures.push(Capture {
            city,
            at: world(pos),
            t: arrive.unwrap_or(volley.max(end_moves)),
            owner: taker,
            razed,
            ordered_raze: ordered,
        });
    }

    // Loot: after the blow that broke into the city, its Gold goes out to the raider.
    for (i, e) in events.iter().enumerate() {
        let Event::CityLooted { city, at, gold, .. } = e else {
            continue;
        };
        let blow = events[..i].iter().rposition(|b| {
            matches!(b, Event::Battle { defender: Defender::City { city: c, .. }, .. } if c == city)
        });
        let raider = blow.and_then(|j| match events[j] {
            Event::Battle {
                attacker,
                attacker_at,
                ..
            } => attacker_at.or_else(|| {
                attacker_unit(attacker)
                    .and_then(|id| units.get(&id))
                    .map(|u| u.pos)
            }),
            _ => None,
        });
        let at_pt = world(*at);
        let t = blow
            .and_then(|j| impact.get(&j).copied())
            .unwrap_or(volley.max(end_moves));
        plan.loots.push(Loot {
            city: *city,
            at: at_pt,
            to: raider.map_or(
                Pt::new(at_pt.x + HEX_SIZE * 1.4, at_pt.y + HEX_SIZE * 0.4),
                world,
            ),
            t: t + 160.0,
            gold: *gold,
            seed: 11 + i as i64 * 19,
        });
        first_at(&mut plan.cue_delay, *at, t + 160.0);
    }

    // A shot-only turn still leaves 600 ms after the volley marker to read the final impact.
    plan.total = TAIL_MS
        + later(
            [volley + 100.0, end_moves]
                .into_iter()
                .chain(plan.clashes.iter().map(|c| c.t + 900.0))
                .chain(plan.deaths.iter().map(|d| d.t + DEATH_MS + 600.0))
                .chain(plan.captures.iter().map(|c| c.t + CAPTURE_MS))
                .chain(plan.loots.iter().map(|l| l.t + LOOT_MS + 400.0))
                .chain(plan.breaches.iter().map(|b| b.t + 900.0))
                .chain(plan.intercepts.iter().map(intercept_end)),
            0.0,
        );
    plan
}
