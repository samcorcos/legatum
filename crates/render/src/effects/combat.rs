//! Shots, clashes, losses, captures, loot and broken Walls, as `app/src/map/combatFxDraw.ts` draws them.

use std::f64::consts::PI;

use legatum_client::combat_fx::{
    Breach, CAPTURE_MS, Capture, Clash, Death, LOOT_MS, Loot, Pt, Shot, ShotKind, rnd,
};

use super::brush::{Brush, Wash};
use super::{Fx, GOLD_TONE, SPARK};
use crate::pieces::ink::Ink;
use crate::pieces::ink::atlas::{INK, INK2, RED, VELLUM};

/// Effects are sized from the hex; this lifts them to read at a distance without swamping the units.
pub(super) const SIZE: f64 = 1.5;
/// Coin metal: a muted brass with a pale highlight.
const BRASS: Ink = Ink::hex(0xc39a3e);
const BRASS_LIGHT: Ink = Ink::hex(0xeedca4);
/// How high over the ground aircraft fly, in hexes.
pub(super) const AIR_HEIGHT: f64 = 1.8;

pub(super) fn ease_out(k: f64) -> f64 {
    1.0 - (1.0 - k) * (1.0 - k)
}

pub(super) fn pt(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}

/// A cloud of puffs: how many, their radius at birth and at the end, how far they spread and drift, and how dense.
pub(super) struct Cloud {
    pub life: f64,
    pub n: i64,
    pub r0: f64,
    pub r1: f64,
    pub spread: f64,
    pub drift: Pt,
    pub alpha: f64,
}

/// A cloud born at `t0` around `c`: its puffs spread, drift and fade.
pub(super) fn cloud(b: &mut Brush, wash: Wash, seed: i64, t: f64, t0: f64, c: Pt, k: Cloud) {
    let dt = t - t0;
    if dt < 0.0 || dt > k.life * 1.3 {
        return;
    }
    let (r0, r1, spread) = (k.r0 * SIZE, k.r1 * SIZE, k.spread * SIZE);
    for i in 0..k.n {
        let own = k.life * (0.75 + rnd(seed, i * 5 + 1) * 0.5);
        let q = dt / own;
        if q >= 1.0 {
            continue;
        }
        let a = rnd(seed, i * 5 + 2) * PI * 2.0;
        let d = spread * (0.35 + rnd(seed, i * 5 + 3) * 0.65) * ease_out(q);
        let p = pt(
            c.x + a.cos() * d + k.drift.x * q,
            c.y + a.sin() * d * 0.6 + k.drift.y * q,
        );
        let born = if q < 0.08 { q / 0.08 } else { 1.0 };
        b.puff(
            wash,
            seed + i,
            p,
            r0 + (r1 - r0) * ease_out(q),
            k.alpha * (1.0 - q) * born,
        );
    }
}

/// Engraved burst: `n` tapered ink wedges out from a point, `red` more in red where the blow landed.
#[allow(clippy::too_many_arguments)]
pub(super) fn rays(
    b: &mut Brush,
    seed: i64,
    t: f64,
    t0: f64,
    c: Pt,
    r: f64,
    n: i64,
    red: i64,
    life: f64,
) {
    let dt = t - t0;
    if !(0.0..=life).contains(&dt) {
        return;
    }
    let r = r * SIZE;
    let k = dt / life;
    let grow = ease_out((k * 2.4).min(1.0));
    let alpha = 1.0 - k * k;
    for (ink, count, is_red) in [(INK, n, false), (RED, red, true)] {
        for i in 0..count {
            let even = if is_red {
                0.5 + i as f64 * 2.2
            } else {
                (i as f64 + 0.5) / n as f64 * PI * 2.0
            };
            let a = even + (rnd(seed, i + if is_red { 50 } else { 0 }) - 0.5) * 0.35;
            let inner = r * (0.22 + 0.45 * k);
            let outer = r * (0.5 + (0.5 + rnd(seed, i + 20) * 0.6) * grow);
            let half = (r * if is_red { 0.07 } else { 0.05 }).max(1.2) * (1.0 - k * 0.5);
            let (sa, ca) = a.sin_cos();
            b.polygon(
                &[
                    pt(c.x + ca * inner - sa * half, c.y + sa * inner + ca * half),
                    pt(c.x + ca * outer, c.y + sa * outer),
                    pt(c.x + ca * inner + sa * half, c.y + sa * inner - ca * half),
                ],
                ink,
                alpha,
            );
        }
    }
}

/// A vellum flash, with a red heart where a blow landed: the instant of a hit, or a muzzle.
pub(super) fn flash(b: &mut Brush, t: f64, t0: f64, c: Pt, r: f64, life: f64, heart: bool) {
    let dt = t - t0;
    if !(0.0..=life).contains(&dt) {
        return;
    }
    let r = r * SIZE;
    let k = dt / life;
    b.circle(c, r * (0.6 + 0.6 * k), VELLUM, 0.9 * (1.0 - k));
    if heart {
        b.circle(c, r * 0.16 * (1.0 - 0.5 * k), SPARK, 1.0 - k);
    }
}

/// Specks thrown up by a heavy blow, falling back.
#[allow(clippy::too_many_arguments)]
pub(super) fn debris(
    b: &mut Brush,
    seed: i64,
    t: f64,
    t0: f64,
    c: Pt,
    r: f64,
    n: i64,
    ink: Ink,
    fade: f64,
) {
    let k = (t - t0) / 620.0;
    if !(0.0..=1.0).contains(&k) {
        return;
    }
    let r = r * SIZE;
    for i in 0..n {
        let a = -PI * (0.1 + rnd(seed, i + 70) * 0.8);
        let v = r * (0.8 + rnd(seed, i + 80) * 0.9);
        let p = pt(
            c.x + a.cos() * v * k,
            c.y + a.sin() * v * k + r * 1.6 * k * k,
        );
        let h = (1.5 + rnd(seed, i + 90) * 2.0) / 2.0;
        b.polygon(
            &[
                pt(p.x - h, p.y - h),
                pt(p.x + h, p.y - h),
                pt(p.x + h, p.y + h),
                pt(p.x - h, p.y + h),
            ],
            ink,
            (1.0 - k) * fade,
        );
    }
}

/// A ring spreading over the ground, on a vellum halo.
#[allow(clippy::too_many_arguments)]
pub(super) fn ring(
    b: &mut Brush,
    t: f64,
    t0: f64,
    c: Pt,
    r0: f64,
    r1: f64,
    life: f64,
    ink: Ink,
    width: f64,
) {
    let k = (t - t0) / life;
    if !(0.0..=1.0).contains(&k) {
        return;
    }
    let r = r0 + (r1 - r0) * ease_out(k);
    let alpha = (1.0 - k) * 0.9;
    b.ellipse_line(c, r, r * 0.72, 0.0, width + 3.0, VELLUM, alpha);
    b.ellipse_line(c, r, r * 0.72, 0.0, width * (1.0 - k * 0.6), ink, alpha);
}

/// A point on a shot's arc at `k` in [0, 1], with the direction of travel.
fn arc_at(a: Pt, b: Pt, height: f64, k: f64) -> (Pt, Pt) {
    let p = pt(
        a.x + (b.x - a.x) * k,
        a.y + (b.y - a.y) * k - 4.0 * height * k * (1.0 - k),
    );
    let d = pt(b.x - a.x, b.y - a.y - 4.0 * height * (1.0 - 2.0 * k));
    let len = d.x.hypot(d.y);
    let len = if len == 0.0 { 1.0 } else { len };
    (p, pt(d.x / len, d.y / len))
}

/// The missiles in flight, drawn last in three coats: trails under shafts under heads.
#[derive(Default)]
pub(super) struct Missiles {
    trails: Vec<Vec<Pt>>,
    shafts: Vec<[Pt; 2]>,
    heads: Vec<[Pt; 3]>,
}

impl Missiles {
    /// A quadratic curve's trail from `a` through the control point `c` to `b`.
    fn trail(&mut self, a: Pt, c: Pt, b: Pt) {
        let curve = |t: f64| {
            let u = 1.0 - t;
            pt(
                u * u * a.x + 2.0 * u * t * c.x + t * t * b.x,
                u * u * a.y + 2.0 * u * t * c.y + t * t * b.y,
            )
        };
        self.trails
            .push((0..=8).map(|i| curve(i as f64 / 8.0)).collect());
    }

    pub(super) fn draw(&self, b: &mut Brush) {
        for t in &self.trails {
            b.line(t, 1.6, INK, 0.45);
        }
        for (width, ink) in [(3.4, VELLUM), (1.6, INK)] {
            for s in &self.shafts {
                b.line(s, width, ink, 1.0);
            }
        }
        for h in &self.heads {
            b.polygon(h, INK, 1.0);
        }
    }
}

fn per_shot(kind: ShotKind) -> i64 {
    match kind {
        ShotKind::Arrows => 6,
        ShotKind::Bolts | ShotKind::Bombs => 3,
        ShotKind::Shot => 4,
        _ => 1,
    }
}

impl Fx<'_> {
    /// One shot: its missiles in flight, and its launch and impact effects.
    pub(super) fn shot(&mut self, s: &Shot, t: f64, missiles: &mut Missiles) {
        use ShotKind as K;
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let (a, z) = (b.screen(s.from), b.screen(s.to));
        let dist = (z.x - a.x).hypot(z.y - a.y);
        let height = s.kind.arc() * dist + if s.kind == K::Shot { 0.0 } else { hp * 0.15 };
        let impact = s.launch + s.flight;
        let unit = if dist == 0.0 { 1.0 } else { dist };
        let (sx, sy) = ((z.x - a.x) / unit, (z.y - a.y) / unit);
        if self.far {
            let k = (t - s.launch) / s.flight;
            if k > 0.0 && k < 1.0 {
                b.circle(arc_at(a, z, height, k).0, 1.8, INK, 1.0);
            }
            let ink = if s.hit { RED } else { INK };
            ring(b, t, impact, z, 2.0, 9.0, 420.0, ink, 1.5);
            return;
        }
        let small = s.kind == K::Shot;
        // The muzzle: flash and a bank of grey-blue smoke for gunpowder; for a city, from its wall.
        if matches!(s.kind, K::Shot | K::Ball | K::Shell | K::Rocket) {
            let at = |k: f64, up: f64| pt(a.x + sx * hp * k, a.y + sy * hp * k - hp * up);
            let size = |shot: f64, gun: f64| hp * if small { shot } else { gun };
            flash(b, t, s.launch, at(0.3, 0.2), size(0.16, 0.26), 110.0, false);
            rays(
                b,
                s.seed + 1,
                t,
                s.launch,
                at(0.35, 0.2),
                size(0.22, 0.36),
                7,
                0,
                160.0,
            );
            // The bank of smoke rolls out in front of the muzzle and lifts, so the gun stays visible behind it.
            cloud(
                b,
                Wash::Smoke,
                s.seed,
                t,
                s.launch,
                at(0.6, 0.3),
                Cloud {
                    life: if small { 1000.0 } else { 1350.0 },
                    n: if small { 3 } else { 5 },
                    r0: hp * 0.12,
                    r1: size(0.32, 0.42),
                    spread: hp * 0.3,
                    drift: pt(sx * hp * 0.5, -hp * 0.6),
                    alpha: 1.0,
                },
            );
        }
        let n = if s.city && s.kind == K::Arrows {
            9
        } else {
            per_shot(s.kind)
        };
        for j in 0..n {
            let many = n > 1;
            let launch = s.launch
                + if many {
                    j as f64 * 26.0 + rnd(s.seed, j + 10) * 40.0
                } else {
                    0.0
                };
            let flight = s.flight
                * if many {
                    0.94 + rnd(s.seed, j + 11) * 0.12
                } else {
                    1.0
                };
            let k = (t - launch) / flight;
            if k < 0.0 {
                continue;
            }
            // Each missile leaves from across the shooter's figure (or along the wall) and lands across the hex.
            let spread = if s.city {
                0.42
            } else if many {
                0.22
            } else {
                0.0
            };
            let off = (rnd(s.seed, j + 12) - 0.5) * 2.0 * spread * hp;
            let from = pt(a.x - sy * off, a.y + sx * off - hp * 0.25);
            let land = if many { 0.34 } else { 0.1 };
            let to = pt(
                z.x + (rnd(s.seed, j + 13) - 0.5) * 2.0 * land * hp,
                z.y + (rnd(s.seed, j + 14) - 0.5) * 1.4 * land * hp,
            );
            let quills = matches!(s.kind, K::Arrows | K::Bolts);
            if k >= 1.0 {
                let age = (t - (launch + flight)) / 420.0;
                if quills && age < 1.0 {
                    // Landed: the shaft stands in the ground a moment.
                    let (_, d) = arc_at(from, to, height, 1.0);
                    let len = (hp * 0.17).max(4.0);
                    let tail = pt(to.x - d.x * len, to.y - d.y * len);
                    b.line(&[tail, to], 1.2, INK, 1.0 - age);
                }
                continue;
            }
            let lift = height * (0.9 + rnd(s.seed, j + 15) * 0.2);
            let (p, d) = arc_at(from, to, lift, k);
            match s.kind {
                K::Arrows | K::Bolts => {
                    let len = (hp * if s.kind == K::Bolts { 0.42 } else { 0.34 }).max(6.0);
                    let tail = pt(p.x - d.x * len, p.y - d.y * len);
                    missiles.shafts.push([tail, p]);
                    // Fletching and a head: a tick each side of the tail, a small barb at the tip.
                    let f = len * 0.28;
                    for side in [-1.0, 1.0] {
                        missiles.shafts.push([
                            tail,
                            pt(
                                tail.x - d.x * f + side * d.y * f * 0.7,
                                tail.y - d.y * f - side * d.x * f * 0.7,
                            ),
                        ]);
                    }
                    let hl = len * 0.22;
                    let barb = |side: f64| {
                        pt(
                            p.x - d.x * hl + side * d.y * hl * 0.45,
                            p.y - d.y * hl - side * d.x * hl * 0.45,
                        )
                    };
                    let tip = pt(p.x + d.x * hl * 0.6, p.y + d.y * hl * 0.6);
                    missiles.heads.push([tip, barb(-1.0), barb(1.0)]);
                    // An ink trail behind it, fading toward the bow.
                    let k0 = (k - 0.22).max(0.0);
                    missiles.trail(
                        arc_at(from, to, height, k0).0,
                        arc_at(from, to, height, (k0 + k) / 2.0).0,
                        p,
                    );
                }
                K::Shot => {
                    let len = hp * 0.5;
                    let tail = pt(p.x - d.x * len, p.y - d.y * len);
                    missiles.trails.push(vec![tail, p]);
                }
                K::Drone => {
                    // The swarm's own painted drone, bobbing on its way in.
                    let size = hp * 0.55;
                    if let Some((pm, w, h)) = self.art.drone(size) {
                        let bob = (k * 18.0).sin() * hp * 0.03;
                        b.image(&pm, pt(p.x, p.y + bob), size * w, size * h, 0.0, 1.0);
                    }
                }
                K::Bombs => {
                    // Bombs fall from the aircraft overhead: a short drop, nose down.
                    let c = pt(to.x, to.y - hp * AIR_HEIGHT * (1.0 - k * k));
                    let (rx, ry) = (hp * 0.04, hp * 0.09);
                    b.ellipse_line(c, rx, ry, -0.35, 2.0, VELLUM, 1.0);
                    b.ellipse(c, rx, ry, -0.35, INK, 1.0);
                }
                K::Stone | K::Ball | K::Shell | K::Rocket => {
                    // The body, its shadow on the ground, and a smoke trail behind a shell.
                    let stone = s.kind == K::Stone;
                    let r = hp
                        * match s.kind {
                            K::Stone => 0.15,
                            K::Ball => 0.11,
                            _ => 0.09,
                        };
                    let ground = pt(
                        from.x + (to.x - from.x) * k,
                        from.y + (to.y - from.y) * k + hp * 0.25,
                    );
                    b.ellipse(ground, r * 1.2, r * 0.45, 0.0, INK, 0.12 + 0.18 * k);
                    if matches!(s.kind, K::Shell | K::Rocket) {
                        for i in 1..9 {
                            let ki = i as f64 / 9.0;
                            if ki > k {
                                break;
                            }
                            let q = arc_at(from, to, height, ki).0;
                            let age = ((t - (launch + ki * flight)) / 650.0).min(1.0);
                            b.puff(
                                Wash::Smoke,
                                s.seed + i * 3,
                                pt(q.x, q.y - age * hp * 0.3),
                                hp * (0.08 + age * 0.16),
                                0.7 * (1.0 - age),
                            );
                        }
                    } else if s.kind == K::Ball {
                        missiles.trail(
                            arc_at(from, to, height, (k - 0.25).max(0.0)).0,
                            arc_at(from, to, height, (k - 0.12).max(0.0)).0,
                            p,
                        );
                    }
                    b.circle(p, r + 1.25, VELLUM, 1.0);
                    b.circle(p, r + 0.5, INK, 1.0);
                    if stone {
                        b.circle(p, r - 0.5, INK2, 1.0);
                        // Hatching on the stone, turning as it flies.
                        let spin = k * 9.0;
                        b.line(
                            &[
                                pt(p.x + spin.cos() * r * 0.6, p.y + spin.sin() * r * 0.6),
                                pt(
                                    p.x - (spin + 0.4).cos() * r * 0.5,
                                    p.y - (spin + 0.4).sin() * r * 0.5,
                                ),
                            ],
                            0.8,
                            VELLUM,
                            1.0,
                        );
                    }
                }
            }
        }
        if s.kind == K::Bombs {
            self.strike_aircraft(s, t, z);
        }
        let b = &mut *self.brush;
        let heavy = matches!(s.kind, K::Stone | K::Ball | K::Shell | K::Rocket | K::Bombs)
            || (s.at_city && s.kind != K::Arrows);
        if !heavy {
            cloud(
                b,
                Wash::Dust,
                s.seed + 5,
                t,
                impact,
                pt(z.x, z.y + hp * 0.1),
                Cloud {
                    life: 700.0,
                    n: if small { 3 } else { 4 },
                    r0: hp * 0.1,
                    r1: hp * 0.32,
                    spread: hp * 0.4,
                    drift: pt(sx * hp * 0.15, -hp * 0.12),
                    alpha: 0.8,
                },
            );
            if s.hit {
                let c = pt(z.x, z.y - hp * 0.25);
                rays(b, s.seed, t, impact, c, hp * 0.42, 5, 2, 260.0);
            }
            return;
        }
        let c = pt(z.x, z.y - hp * 0.15);
        flash(b, t, impact, c, hp * 0.32, 170.0, s.hit);
        let red = if s.hit { 3 } else { 0 };
        rays(b, s.seed, t, impact, c, hp * 0.75, 12, red, 380.0);
        ring(b, t, impact, z, hp * 0.3, hp * 1.4, 520.0, INK, 2.0);
        cloud(
            b,
            Wash::Dust,
            s.seed + 5,
            t,
            impact,
            z,
            Cloud {
                life: 1000.0,
                n: 5,
                r0: hp * 0.14,
                r1: hp * 0.42,
                spread: hp * 0.7,
                drift: pt(0.0, -hp * 0.45),
                alpha: 0.95,
            },
        );
        let chips = if s.at_city { INK2 } else { INK };
        let c = pt(z.x, z.y - hp * 0.1);
        debris(b, s.seed, t, impact, c, hp * 0.9, 12, chips, 1.0);
        if matches!(s.kind, K::Shell | K::Rocket | K::Bombs) {
            cloud(
                b,
                Wash::Soot,
                s.seed + 9,
                t,
                impact + 60.0,
                pt(z.x, z.y - hp * 0.2),
                Cloud {
                    life: 1500.0,
                    n: 5,
                    r0: hp * 0.18,
                    r1: hp * 0.6,
                    spread: hp * 0.25,
                    drift: pt(hp * 0.1, -hp * 1.1),
                    alpha: 0.85,
                },
            );
        }
    }

    pub(super) fn clash(&mut self, c: &Clash, t: f64) {
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let (a, z) = (b.screen(c.from), b.screen(c.to));
        let (dx, dy) = (z.x - a.x, z.y - a.y);
        let p = pt(a.x + dx * 0.62, a.y + dy * 0.62 - hp * 0.2);
        if self.far {
            let ink = if c.hit { RED } else { INK };
            ring(b, t, c.t, p, 2.0, 10.0, 420.0, ink, 1.6);
            return;
        }
        let d = dx.hypot(dy);
        let ux = dx / if d == 0.0 { 1.0 } else { d };
        // Riders kick up a dust trail on the charge.
        if c.mounted {
            cloud(
                b,
                Wash::Dust,
                c.seed + 3,
                t,
                c.t - c.step_ms * 0.45,
                pt(a.x + dx * 0.25, a.y + dy * 0.25 + hp * 0.25),
                Cloud {
                    life: 900.0,
                    n: 4,
                    r0: hp * 0.12,
                    r1: hp * 0.4,
                    spread: hp * 0.3,
                    drift: pt(-ux * hp * 0.3, -hp * 0.15),
                    alpha: 0.75,
                },
            );
        }
        // Muskets and rifles volley as the lines close.
        if c.guns {
            let m = pt(a.x + dx * 0.2, a.y + dy * 0.2 - hp * 0.2);
            let fire = c.t - c.step_ms * 0.3;
            flash(b, t, fire, m, hp * 0.14, 100.0, false);
            cloud(
                b,
                Wash::Smoke,
                c.seed + 4,
                t,
                fire,
                m,
                Cloud {
                    life: 1000.0,
                    n: 3,
                    r0: hp * 0.1,
                    r1: hp * 0.4,
                    spread: hp * 0.3,
                    drift: pt(ux * hp * 0.2, -hp * 0.35),
                    alpha: 0.85,
                },
            );
        }
        flash(b, t, c.t, p, hp * 0.26, 150.0, c.hit);
        let red = if c.hit { 2 } else { 0 };
        rays(b, c.seed, t, c.t, p, hp * 0.62, 8, red, 330.0);
        cloud(
            b,
            Wash::Dust,
            c.seed,
            t,
            c.t,
            pt(p.x, p.y + hp * 0.25),
            Cloud {
                life: 950.0,
                n: if c.at_city { 6 } else { 4 },
                r0: hp * 0.14,
                r1: hp * 0.5,
                spread: hp * 0.55,
                drift: pt(ux * hp * 0.2, -hp * 0.25),
                alpha: 0.9,
            },
        );
        let (n, ink) = if c.at_city { (9, INK2) } else { (5, INK) };
        debris(b, c.seed, t, c.t, p, hp * 0.7, n, ink, 1.0);
    }

    pub(super) fn death(&mut self, d: &Death, t: f64, at: Pt) {
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let p = b.screen(at);
        if self.far {
            ring(b, t, d.t, p, 3.0, 12.0, 520.0, RED, 2.0);
            return;
        }
        let c = pt(p.x, p.y - hp * 0.2);
        rays(b, d.seed, t, d.t, c, hp * 0.5, 6, 3, 380.0);
        // Dust where it falls, as the figure topples.
        cloud(
            b,
            Wash::Dust,
            d.seed + 2,
            t,
            d.t + 220.0,
            pt(p.x, p.y + hp * 0.3),
            Cloud {
                life: 900.0,
                n: 4,
                r0: hp * 0.1,
                r1: hp * 0.32,
                spread: hp * 0.45,
                drift: pt(0.0, -hp * 0.1),
                alpha: 0.9,
            },
        );
        cloud(
            b,
            Wash::Soot,
            d.seed,
            t,
            d.t + 80.0,
            pt(p.x, p.y - hp * 0.1),
            Cloud {
                life: 1500.0,
                n: 5,
                r0: hp * 0.12,
                r1: hp * 0.5,
                spread: hp * 0.22,
                drift: pt(hp * 0.08, -hp * 0.95),
                alpha: 0.8,
            },
        );
    }

    pub(super) fn capture(&mut self, c: &Capture, t: f64) {
        let owner = self.color_of(c.owner);
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let p = b.screen(c.at);
        let city = c.city.0 as i64;
        if self.far {
            ring(b, t, c.t, p, 4.0, 18.0, 800.0, owner, 2.5);
            return;
        }
        if c.razed {
            cloud(
                b,
                Wash::Soot,
                city + 31,
                t,
                c.t,
                pt(p.x, p.y - hp * 0.2),
                Cloud {
                    life: CAPTURE_MS * 1.4,
                    n: 9,
                    r0: hp * 0.2,
                    r1: hp * 0.75,
                    spread: hp * 0.5,
                    drift: pt(hp * 0.2, -hp * 1.6),
                    alpha: 0.9,
                },
            );
            debris(b, city, t, c.t, p, hp, 10, RED, 1.0);
            let left = c.t + CAPTURE_MS - t;
            if c.ordered_raze && t >= c.t && left > 0.0 {
                let alpha = ((t - c.t) / 180.0).min(left / 300.0).min(1.0);
                let px = (hp * 0.32).max(12.0);
                self.words("Razed", px, INK, pt(p.x, p.y - hp * 0.9), alpha);
            }
            return;
        }
        // The city falls: a shock of ink rings (the taker's colour inside) and dust off the walls.
        ring(b, t, c.t, p, hp * 0.6, hp * 2.1, 950.0, INK, 2.6);
        ring(b, t, c.t + 140.0, p, hp * 0.5, hp * 1.6, 900.0, owner, 3.2);
        cloud(
            b,
            Wash::Dust,
            city + 21,
            t,
            c.t,
            pt(p.x, p.y + hp * 0.2),
            Cloud {
                life: 1300.0,
                n: 10,
                r0: hp * 0.18,
                r1: hp * 0.6,
                spread: hp * 1.1,
                drift: pt(0.0, -hp * 0.2),
                alpha: 0.85,
            },
        );
    }

    /// Raiders loot a city: dust off the gate, then coins arc low out of the city to the raider, one after another, and
    /// the Gold taken rises under the city as "−N" with the Gold icon (never red: red is health lost).
    pub(super) fn loot(&mut self, l: &Loot, t: f64) {
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let (a, z) = (b.screen(l.at), b.screen(l.to));
        if self.far {
            let ink = if l.gold > 0 { BRASS } else { INK };
            ring(b, t, l.t, a, 4.0, 16.0, 800.0, ink, 2.2);
            return;
        }
        cloud(
            b,
            Wash::Dust,
            l.seed,
            t,
            l.t,
            pt(a.x, a.y + hp * 0.2),
            Cloud {
                life: 1100.0,
                n: 6,
                r0: hp * 0.14,
                r1: hp * 0.45,
                spread: hp * 0.6,
                drift: pt((z.x - a.x) * 0.25, -hp * 0.2),
                alpha: 0.8,
            },
        );
        if l.gold <= 0 {
            return;
        }
        let r = (hp * 0.08).max(3.0);
        let rim = (hp / 70.0).max(1.0);
        for i in 0..6 {
            let t0 = l.t + 120.0 + i as f64 * 95.0 + rnd(l.seed, i) * 40.0;
            let k = (t - t0) / 850.0;
            if !(0.0..=1.2).contains(&k) {
                continue;
            }
            let kk = ease_out(k.min(1.0));
            let end = pt(
                z.x + (rnd(l.seed, i + 10) - 0.5) * hp * 0.3,
                z.y + (rnd(l.seed, i + 20) - 0.5) * hp * 0.2,
            );
            // Low arcs from the city's foot, so the coins stay clear of its banner.
            let start = pt(a.x, a.y + hp * 0.2);
            let c = pt(
                start.x + (end.x - start.x) * kk,
                start.y + (end.y - start.y) * kk
                    - (PI * kk).sin() * hp * (0.22 + rnd(l.seed, i + 30) * 0.1),
            );
            let alpha = if k <= 1.0 {
                (k * 6.0).min(1.0)
            } else {
                1.0 - (k - 1.0) / 0.2
            };
            // A coin turning in flight: its width swings as it spins, and a pale glint shows its face.
            let turn = ((t - t0) / 90.0 + i as f64).cos().abs();
            let w = r * (0.3 + 0.7 * turn);
            b.ellipse(c, w, r, 0.0, BRASS, alpha);
            b.ellipse_line(c, w, r, 0.0, rim, INK2, alpha);
            if turn > 0.5 {
                let glint = pt(c.x - w * 0.25, c.y - r * 0.3);
                b.ellipse(glint, w * 0.35, r * 0.3, 0.0, BRASS_LIGHT, alpha);
            }
        }
        // The amount taken, under the city.
        let dt = t - (l.t + 200.0);
        if (0.0..LOOT_MS).contains(&dt) {
            let rise = ease_out((dt / LOOT_MS).min(1.0)) * hp * 0.25;
            let size = (hp * 0.3).max(12.0);
            let alpha = (dt / 150.0).min((LOOT_MS - dt) / 300.0).min(1.0);
            let y = a.y + hp * 0.75 - rise;
            self.gold_taken(l.gold, size, GOLD_TONE, pt(a.x, y), alpha);
        }
    }

    /// A short engraved fracture at the front of the city's ring, then falling masonry.
    pub(super) fn breach(&mut self, x: &Breach, t: f64) {
        let b = &mut *self.brush;
        let hp = self.hex_px;
        let dt = t - x.t;
        if !(0.0..=900.0).contains(&dt) {
            return;
        }
        let mut p = b.screen(x.at);
        if self.far {
            p.y += super::CITY_DROP * self.hex_px / super::HEX_SIZE;
        }
        let r = hp * 0.22;
        let alpha = 1.0 - dt / 900.0;
        let crack = [(-0.25, -0.25), (0.08, 0.05), (-0.10, 0.20), (0.22, 0.45)]
            .map(|(x, y)| pt(p.x + r * x, p.y + r * y));
        b.line(&crack, (hp / 45.0).max(1.0), INK, alpha);
        if !self.far {
            let c = pt(p.x, p.y + r * 0.3);
            debris(
                b,
                x.city.0 as i64,
                t,
                x.t + 120.0,
                c,
                r * 0.55,
                7,
                INK2,
                1.0,
            );
        }
    }
}
