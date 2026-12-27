//! Air strikes met in the air: where they meet, which aircraft fly, and where both are at a moment.

use legatum_core::Event;
use legatum_core::data::{is_aircraft, unit_era_tier};
use legatum_core::hex::Hex;
use legatum_core::types::{PlayerId, UnitKind};
use legatum_core::view::PlayerView;
use serde::Serialize;

use super::{HEX_SIZE, Intercept, Pt, clamp01, ease_in_out, rnd};

pub(super) const INTERCEPT_APPROACH_MS: f64 = 1500.0;
pub(super) const INTERCEPT_EXCHANGE_MS: f64 = 950.0;
pub const INTERCEPT_FALL_MS: f64 = 1400.0;
const INTERCEPT_LEAVE_MS: f64 = 1300.0;
pub(super) const INTERCEPT_GAP_MS: f64 = 900.0;
/// How long the "Intercepted" plate stays up after the first burst.
pub const INTERCEPT_LABEL_MS: f64 = 2600.0;
/// How long the Fighter takes from its base to the striker's tail, and home again.
pub const FIGHTER_CLIMB_MS: f64 = 1100.0;
const FIGHTER_HOME_MS: f64 = 1500.0;
/// The bursts of the exchange (ms from the meeting).
pub const INTERCEPT_BURSTS: [f64; 3] = [0.0, 340.0, 680.0];
const INTERCEPT_RUN_HEX: f64 = 3.4;
const TURN_MS: f64 = 700.0;

/// When the last of an interception has left the screen.
pub fn intercept_end(x: &Intercept) -> f64 {
    (x.t_meet + INTERCEPT_LABEL_MS)
        .max(x.t_out + INTERCEPT_FALL_MS + 1200.0)
        .max(x.t_out + 700.0 + INTERCEPT_LEAVE_MS)
        .max(x.t_out + FIGHTER_HOME_MS)
}

/// A Battle that is an air strike met in the air: an aircraft fought hand to hand.
pub(super) fn is_interception(e: &Event) -> bool {
    matches!(
        e,
        Event::Battle {
            ranged: false,
            air_strike: true,
            ..
        }
    )
}

/// Mobile aircraft meet over the raid target. A battery meets its attacker on approach to the city.
pub fn interception_hex(e: &Event) -> Option<Hex> {
    let Event::Battle {
        at,
        attacker_at,
        meeting,
        ranged: false,
        air_strike: true,
        ..
    } = e
    else {
        return None;
    };
    if *meeting {
        return Some(*at);
    }
    let Some(from) = attacker_at.filter(|f| f.distance(*at) >= 2) else {
        return Some(*at);
    };
    let toward = |h: Hex| {
        let mut best = h;
        for n in h.neighbors() {
            if n.distance(from) < best.distance(from) {
                best = n;
            }
        }
        best
    };
    let one = toward(*at);
    Some(if from.distance(*at) >= 4 {
        toward(one)
    } else {
        one
    })
}

/// The aircraft a rival air strike is drawn with when its kind is not your own: the kind your sightings name, else
/// the striking empire's bomber for its era.
pub(super) fn rival_strike_craft(
    owner: PlayerId,
    attacker_at: Option<Hex>,
    dogfight: bool,
    before: Option<&PlayerView>,
    after: &PlayerView,
) -> UnitKind {
    let base = attacker_at.and_then(|h| {
        after
            .cities
            .iter()
            .chain(before.into_iter().flat_map(|b| &b.cities))
            .find(|c| c.pos == h)
            .map(|c| c.id)
    });
    let mut contacts: Vec<(u32, Option<legatum_core::types::CityId>, UnitKind)> = after
        .air_contacts
        .iter()
        .filter(|c| c.owner == owner)
        .filter_map(|c| Some((c.turn, c.city, c.kind.filter(|&k| is_aircraft(k))?)))
        .collect();
    contacts.sort_by_key(|c| std::cmp::Reverse(c.0));
    let from_base = base.and_then(|base| {
        contacts
            .iter()
            .find(|c| c.1 == Some(base))
            .map(|c| c.2)
            .or_else(|| {
                after
                    .air_sightings
                    .iter()
                    .find(|s| s.owner == owner && s.city == base && is_aircraft(s.kind))
                    .map(|s| s.kind)
            })
    });
    let latest = contacts
        .first()
        .filter(|c| c.0 + 1 >= after.turn)
        .map(|c| c.2);
    let named = from_base.or(latest);
    if dogfight {
        return named
            .filter(|&k| legatum_core::data::is_fighter(k))
            .unwrap_or(UnitKind::Fighter);
    }
    named.unwrap_or_else(|| {
        let era = after
            .players
            .iter()
            .find(|p| p.id == owner)
            .map_or(1, |p| p.era)
            .max(1)
            - 1;
        [
            UnitKind::StealthBomber,
            UnitKind::JetBomber,
            UnitKind::Bomber,
        ]
        .into_iter()
        .find(|&k| unit_era_tier(k) <= era)
        .unwrap_or(UnitKind::Biplane)
    })
}

/// An aircraft in the air at one moment: its ground position, altitude (share of the cruising height), heading, roll
/// and opacity, and how much smoke it trails.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct AirPose {
    pub x: f64,
    pub y: f64,
    pub alt: f64,
    pub ang: f64,
    pub roll: f64,
    pub alpha: f64,
    pub smoke: f64,
}

fn unit_dir(a: Pt, b: Pt) -> Pt {
    let d = a.dist(b);
    if d > 0.5 {
        Pt::new((b.x - a.x) / d, (b.y - a.y) / d)
    } else {
        Pt::new(1.0, 0.0)
    }
}

/// A shot-down aircraft: it slews off to one side and back from where it was heading, loses height ever faster, yaws
/// and rolls, trailing smoke; None once it has hit the ground.
fn fall_pose(p: Pt, u: Pt, speed: f64, dt: f64, side: f64) -> Option<AirPose> {
    let k = dt / INTERCEPT_FALL_MS;
    if k > 1.0 {
        return None;
    }
    let (sin, cos) = (side * 2.5).sin_cos();
    let off = Pt::new(u.x * cos - u.y * sin, u.x * sin + u.y * cos);
    let d = u.lerp(off, ease_in_out(clamp01(k * 1.6)));
    let run = speed * dt * (1.0 - 0.4 * k);
    Some(AirPose {
        x: p.x + d.x * run,
        y: p.y + d.y * run,
        alt: 1.0 - k * k,
        ang: d.y.atan2(d.x) + side * 0.4 * k,
        roll: side * k * 2.4,
        alpha: ((1.0 - k) * 12.0).min(1.0),
        smoke: 1.0,
    })
}

/// A Fighter that came through: it peels off and flies home, losing height as it nears its city.
fn home_pose(p: Pt, u: Pt, base: Pt, dt: f64, smoke: f64) -> Option<AirPose> {
    let k = dt / FIGHTER_HOME_MS;
    if k > 1.0 {
        return None;
    }
    let c = Pt::new(p.x + u.x * HEX_SIZE * 1.1, p.y + u.y * HEX_SIZE * 1.1);
    let e = ease_in_out(k);
    let q = 1.0 - e;
    let bezier = |p: f64, c: f64, b: f64| q * q * p + 2.0 * q * e * c + e * e * b;
    let slope = |p: f64, c: f64, b: f64| 2.0 * q * (c - p) + 2.0 * e * (b - c);
    Some(AirPose {
        x: bezier(p.x, c.x, base.x),
        y: bezier(p.y, c.y, base.y),
        alt: 1.0 - 0.6 * e,
        ang: slope(p.y, c.y, base.y).atan2(slope(p.x, c.x, base.x)),
        roll: 0.0,
        alpha: ((1.0 - k) * 3.0).min(1.0),
        smoke: smoke * (1.0 - k),
    })
}

/// A survivor breaking off: a banked half-turn toward `side`, then away the way it came, fading out.
fn break_pose(p: Pt, u: Pt, speed: f64, dt: f64, side: f64, smoke: f64) -> Option<AirPose> {
    let r = speed * TURN_MS / std::f64::consts::PI;
    let perp = Pt::new(-u.y * side, u.x * side);
    if dt <= TURN_MS {
        let (sin, cos) = (std::f64::consts::PI * ease_in_out(dt / TURN_MS)).sin_cos();
        return Some(AirPose {
            x: p.x + u.x * r * sin + perp.x * r * (1.0 - cos),
            y: p.y + u.y * r * sin + perp.y * r * (1.0 - cos),
            alt: 1.0,
            ang: (u.y * cos + perp.y * sin).atan2(u.x * cos + perp.x * sin),
            roll: side * 0.5 * sin,
            alpha: 1.0,
            smoke,
        });
    }
    let after = dt - TURN_MS;
    let alpha = 1.0 - after / INTERCEPT_LEAVE_MS;
    if alpha <= 0.0 {
        return None;
    }
    let back = speed * 1.3 * after;
    Some(AirPose {
        x: p.x + perp.x * 2.0 * r - u.x * back,
        y: p.y + perp.y * 2.0 * r - u.y * back,
        alt: 1.0,
        ang: (-u.y).atan2(-u.x),
        roll: 0.0,
        alpha,
        smoke: smoke * alpha,
    })
}

/// An angle brought into (-pi, pi].
fn wrap(a: f64) -> f64 {
    a.sin().atan2(a.cos())
}

/// Both aircraft of an interception at `t` (None: not in the air at that moment): the striker, then the Fighter.
/// Ground positions; the drawing lifts each by its altitude.
pub fn intercept_poses(x: &Intercept, t: f64) -> (Option<AirPose>, Option<AirPose>) {
    let u = unit_dir(x.striker_from, x.meet);
    let ang = u.y.atan2(u.x);
    let run = HEX_SIZE * INTERCEPT_RUN_HEX;
    let speed = run / INTERCEPT_APPROACH_MS;
    // Met, it is slowed and held short of its target while the fight goes on.
    let cruise = speed * 0.25;
    let side = if rnd(x.seed, 1) < 0.5 { -1.0 } else { 1.0 };
    let perp = Pt::new(-u.y, u.x);
    let striker_in = |tt: f64| {
        let dt = tt.min(x.t_out) - x.t_meet;
        Pt::new(x.meet.x + u.x * cruise * dt, x.meet.y + u.y * cruise * dt)
    };
    let level = |p: Pt, ang: f64, alpha: f64, smoke: f64| AirPose {
        x: p.x,
        y: p.y,
        alt: 1.0,
        ang,
        roll: 0.0,
        alpha,
        smoke,
    };
    let striker = if t < x.t0 {
        None
    } else if t <= x.t_meet {
        let k = (t - x.t0) / INTERCEPT_APPROACH_MS;
        let back = run * (1.0 - k);
        let p = Pt::new(x.meet.x - u.x * back, x.meet.y - u.y * back);
        Some(level(p, ang, (k * 5.0).min(1.0), 0.0))
    } else if t <= x.t_out {
        let smoking = x.striker_hit && t > x.t_meet + 300.0;
        Some(level(
            striker_in(t),
            ang,
            1.0,
            if smoking { 0.45 } else { 0.0 },
        ))
    } else {
        let p = striker_in(x.t_out);
        if x.striker_down {
            fall_pose(p, u, speed * 0.5, t - x.t_out, side)
        } else {
            let smoke = if x.striker_hit { 0.45 } else { 0.0 };
            break_pose(p, u, cruise, t - x.t_out, side, smoke)
        }
    };
    if x.fighter.is_none() {
        return (striker, None);
    }
    // It flies out at the striker, wheels round and settles off its flank and a little behind, guns on it.
    let wing = -side;
    let flank = |tt: f64| {
        let p = striker_in(tt);
        Pt::new(
            p.x - u.x * HEX_SIZE * 1.05 + perp.x * wing * HEX_SIZE * 0.85,
            p.y - u.y * HEX_SIZE * 1.05 + perp.y * wing * HEX_SIZE * 0.85,
        )
    };
    let aim_at = |f: Pt, tt: f64| {
        let p = striker_in(tt);
        ang + wrap((p.y - f.y).atan2(p.x - f.x) - ang) * 0.5
    };
    let t_launch = x.t_meet - FIGHTER_CLIMB_MS;
    let fighter = if t < t_launch {
        None
    } else if t <= x.t_meet {
        let k = (t - t_launch) / FIGHTER_CLIMB_MS;
        let e = 1.0 - (1.0 - k) * (1.0 - k);
        let target = flank(x.t_meet);
        let dir = unit_dir(x.base, target);
        let climb = dir.y.atan2(dir.x);
        // The wheel onto the striker's heading, always turning toward its own wing.
        let mut turn = wrap(aim_at(target, x.t_meet) - climb);
        if (turn == 0.0 || turn.signum() != wing) && turn.abs() > 0.3 {
            turn += wing * std::f64::consts::TAU;
        }
        let blend = ease_in_out(clamp01((k - 0.45) / 0.55));
        // Bowed out toward its wing as it wheels, so the turn reads as a turn.
        let bow = (std::f64::consts::PI * k).sin() * HEX_SIZE * 0.5;
        let p = x.base.lerp(target, e);
        Some(AirPose {
            x: p.x + perp.x * wing * bow,
            y: p.y + perp.y * wing * bow,
            alt: 0.3 + 0.7 * e,
            ang: climb + turn * blend,
            roll: wing * 0.6 * (std::f64::consts::PI * blend).sin(),
            alpha: (k * 6.0).min(1.0),
            smoke: 0.0,
        })
    } else if t <= x.t_out {
        let f = flank(t);
        let smoking = x.fighter_hit && t > x.t_meet + 450.0;
        Some(level(f, aim_at(f, t), 1.0, if smoking { 0.4 } else { 0.0 }))
    } else {
        let p = flank(x.t_out);
        if x.fighter_down {
            fall_pose(p, u, speed * 0.7, t - x.t_out, wing)
        } else {
            let smoke = if x.fighter_hit { 0.4 } else { 0.0 };
            home_pose(p, u, x.base, t - x.t_out, smoke)
        }
    };
    (striker, fighter)
}

/// Where each shot-down aircraft hits the ground, and when.
pub fn intercept_impacts(x: &Intercept) -> Vec<(Pt, f64)> {
    if !x.striker_down && !x.fighter_down {
        return Vec::new();
    }
    let t = x.t_out + INTERCEPT_FALL_MS;
    let (striker, fighter) = intercept_poses(x, t - 1.0);
    [(x.striker_down, striker), (x.fighter_down, fighter)]
        .into_iter()
        .filter_map(|(down, pose)| pose.filter(|_| down).map(|p| (Pt::new(p.x, p.y), t)))
        .collect()
}
