//! Aircraft: a strike's pass over its target, and strikes met in the air.

use legatum_client::combat_fx::{
    AirPose, INTERCEPT_BURSTS, INTERCEPT_LABEL_MS, Intercept, Pt, Shot, ShotKind,
    intercept_impacts, intercept_poses, rnd,
};
use legatum_core::data::unit_name;
use legatum_core::types::UnitKind;

use super::brush::{Brush, Wash};
use super::combat::{AIR_HEIGHT, Cloud, SIZE, cloud, debris, ease_out, flash, pt, rays, ring};
use super::{Fx, GOOD, HEX_SIZE};
use crate::noise::js_round;
use crate::pieces::ink::atlas::{INK, INK2, RED, VELLUM};

/// Where an interception's slip may stand, first choice first: hexes aside from the meeting, on the
/// side away from the Fighter's city, and up from its usual height.
const SLIP_SPOTS: [(f64, f64); 8] = [
    (0.9, 0.0),
    (-0.9, 0.0),
    (2.2, 0.0),
    (-2.2, 0.0),
    (0.9, 1.0),
    (-0.9, 1.0),
    (2.2, 1.0),
    (-2.2, 1.0),
];

/// How wide each aircraft flies, in hexes, along its longer side.
fn span(craft: UnitKind) -> f64 {
    match craft {
        UnitKind::Biplane => 1.0,
        UnitKind::Bomber | UnitKind::JetBomber => 1.6,
        UnitKind::StealthFighter => 1.2,
        UnitKind::StealthBomber => 1.7,
        _ => 1.1,
    }
}

/// How far through its pass a strike's aircraft is (0..1); None before it comes into view and once it has gone.
fn pass_progress(s: &Shot, t: f64) -> Option<f64> {
    if s.kind != ShotKind::Bombs {
        return None;
    }
    let pass = s.flight * 2.6;
    let k = (t - (s.launch - pass / 2.0)) / pass;
    (0.0..=1.0).contains(&k).then_some(k)
}

/// Tracer fire during a burst: short dashes of light that cross in a blink.
fn tracers(b: &mut Brush, from: Pt, to: Pt, t: f64, t0: f64, seed: i64, hp: f64) {
    for j in 0..4 {
        let k = (t - t0 - j as f64 * 55.0) / 170.0;
        if !(0.0..=1.0).contains(&k) {
            continue;
        }
        let end = pt(
            to.x + (rnd(seed, j) - 0.5) * hp * 0.22,
            to.y + (rnd(seed, j + 7) - 0.5) * hp * 0.16,
        );
        let (dx, dy) = (end.x - from.x, end.y - from.y);
        let d = dx.hypot(dy).max(1e-9);
        let len = (d * 0.4).min(hp * 0.22);
        let head = pt(from.x + dx * k, from.y + dy * k);
        let tail = pt(head.x - dx / d * len, head.y - dy / d * len);
        // A vermilion streak on a vellum halo, so it reads over sand, grass and sea alike.
        b.line(&[tail, head], 3.2, VELLUM, 0.85);
        b.line(&[tail, head], 1.5, RED, 1.0);
    }
    flash(b, t, t0, from, hp * 0.05, 90.0, false);
}

/// What came of an interception (`interceptCaption`).
fn intercept_caption(x: &Intercept) -> String {
    let whose = |mine: bool, kind: UnitKind| {
        let your = if mine { "Your " } else { "" };
        format!("{your}{} shot down", unit_name(kind))
    };
    match (x.striker_down, x.fighter_down, x.fighter) {
        (true, true, _) => "Both aircraft shot down".into(),
        (true, false, _) => whose(x.striker_mine, x.striker),
        (false, true, Some(f)) => whose(x.fighter_mine, f),
        _ if x.fighter_hit => "Both Fighters engaged".into(),
        _ => "The strike did not land".into(),
    }
}

/// Bad news for the viewer: one of its aircraft lost, or its strike met with nothing to show for it.
fn intercept_bad(x: &Intercept) -> bool {
    if x.striker_down || x.fighter_down {
        (x.striker_down && x.striker_mine) || (x.fighter_down && x.fighter_mine)
    } else {
        !x.fighter_hit && x.striker_mine && !x.fighter_mine
    }
}

impl Fx<'_> {
    /// The strike's aircraft crossing high over the target on its way from its base, its shadow sliding over the
    /// ground below, dropping its bombs as it passes.
    pub(super) fn strike_aircraft(&mut self, s: &Shot, t: f64, target: Pt) {
        let Some(k) = pass_progress(s, t) else {
            return;
        };
        let hp = self.hex_px;
        let (dx, dy) = (s.to.x - s.from.x, s.to.y - s.from.y);
        let d = dx.hypot(dy);
        let d = if d == 0.0 { 1.0 } else { d };
        let (ux, uy) = (dx / d, dy / d);
        let run = hp * 5.5;
        let c = pt(
            target.x + ux * run * (k - 0.5),
            target.y - hp * AIR_HEIGHT + uy * run * (k - 0.5),
        );
        let fade = (k * 6.0).min((1.0 - k) * 6.0).min(1.0);
        let ang = uy.atan2(ux);
        let ground = pt(c.x + hp * 0.5, c.y + hp * AIR_HEIGHT);
        self.brush
            .ellipse(ground, hp * 0.6, hp * 0.18, ang, INK, 0.16 * fade);
        let craft = s.craft.unwrap_or(UnitKind::Bomber);
        self.aircraft(craft, c, hp * span(craft), ang, 1.0, fade);
    }

    /// An aircraft's painted plan view, `size` px along its longer side, foreshortened across its wings by `squash`.
    fn aircraft(&mut self, craft: UnitKind, c: Pt, size: f64, ang: f64, squash: f64, alpha: f64) {
        if let Some((pm, w, h)) = self.art.plan(craft, size) {
            self.brush
                .image(&pm, c, size * w, size * h * squash, ang, alpha);
        }
    }

    /// The air position (screen) of a pose: its ground point lifted by its altitude.
    fn air_at(&self, p: &AirPose) -> Pt {
        let g = self.brush.screen(pt(p.x, p.y));
        pt(g.x, g.y - self.hex_px * AIR_HEIGHT * p.alt)
    }

    /// One aircraft of an interception: banked by its roll, its shadow on the ground.
    fn plane(&mut self, craft: UnitKind, pose: &AirPose) {
        let hp = self.hex_px;
        let g = self.brush.screen(pt(pose.x, pose.y));
        self.brush.ellipse(
            pt(g.x + hp * 0.5 * pose.alt, g.y),
            hp * 0.5,
            hp * 0.15,
            pose.ang,
            INK,
            0.16 * pose.alpha * (0.4 + 0.6 * pose.alt),
        );
        let size = hp * span(craft) * (0.82 + 0.18 * pose.alt);
        let bank = pose.roll.cos().abs().max(0.42);
        let c = self.air_at(pose);
        self.aircraft(craft, c, size, pose.ang, bank, pose.alpha);
    }

    /// Smoke streaming behind a damaged or falling aircraft: puffs left where it was a moment ago.
    fn trail(&mut self, x: &Intercept, fighter: bool, t: f64, seed: i64) {
        let hp = self.hex_px;
        for i in (1..=9).rev() {
            let (s, f) = intercept_poses(x, t - i as f64 * 65.0);
            let Some(p) = (if fighter { f } else { s }).filter(|p| p.smoke > 0.0) else {
                continue;
            };
            let c = self.air_at(&p);
            let falling = p.smoke >= 1.0;
            let n = i as f64;
            self.brush.puff(
                if falling { Wash::Soot } else { Wash::Smoke },
                seed + i,
                pt(c.x + (rnd(seed, i) - 0.5) * hp * 0.08, c.y - hp * 0.03 * n),
                hp * (0.07 + 0.03 * n) * SIZE,
                p.smoke * p.alpha * if falling { 0.7 } else { 0.45 } * (1.0 - n / 10.0),
            );
        }
    }

    pub(super) fn intercept(&mut self, x: &Intercept, t: f64) {
        let hp = self.hex_px;
        if self.far {
            let m = self.brush.screen(x.meet);
            ring(self.brush, t, x.t_meet, m, 3.0, 12.0, 520.0, INK, 2.0);
            self.intercept_label(x, t);
            return;
        }
        let (striker, fighter) = intercept_poses(x, t);
        self.trail(x, false, t, x.seed);
        if x.fighter.is_some() {
            self.trail(x, true, t, x.seed + 50);
        }
        // The exchange: the Fighter's guns from behind the striker (its gunners answering when the Fighter is hit), or
        // the Air Defence's from the city.
        for (i, burst) in INTERCEPT_BURSTS.into_iter().enumerate() {
            let t0 = x.t_meet + burst;
            let i = i as i64;
            let Some(s) = striker.filter(|_| (t0..=t0 + 400.0).contains(&t)) else {
                continue;
            };
            let s_air = self.air_at(&s);
            if x.fighter.is_some() {
                let Some(f) = fighter else { continue };
                let f_air = self.air_at(&f);
                let nose = pt(
                    f_air.x + f.ang.cos() * hp * 0.3,
                    f_air.y + f.ang.sin() * hp * 0.3,
                );
                let b = &mut *self.brush;
                tracers(b, nose, s_air, t, t0, x.seed + i * 11, hp);
                if x.fighter_hit && i > 0 {
                    tracers(b, s_air, f_air, t, t0 + 120.0, x.seed + i * 13, hp);
                    rays(b, x.seed + i, t, t0 + 290.0, f_air, hp * 0.3, 5, 1, 220.0);
                }
            } else {
                let b = &mut *self.brush;
                let g = b.screen(x.base);
                let guns = pt(g.x, g.y - hp * 0.2);
                tracers(b, guns, s_air, t, t0, x.seed + i * 11, hp);
                // Flak bursting around the striker.
                for j in 0..3 {
                    let ft = t0 + 140.0 + j as f64 * 80.0;
                    let c = pt(
                        s_air.x + (rnd(x.seed, i * 9 + j) - 0.5) * hp * 0.9,
                        s_air.y + (rnd(x.seed, i * 9 + j + 3) - 0.5) * hp * 0.6,
                    );
                    cloud(
                        b,
                        Wash::Soot,
                        x.seed + i * 5 + j,
                        t,
                        ft,
                        c,
                        Cloud {
                            life: 700.0,
                            n: 2,
                            r0: hp * 0.05,
                            r1: hp * 0.16,
                            spread: hp * 0.12,
                            drift: pt(0.0, -hp * 0.1),
                            alpha: 0.85,
                        },
                    );
                    flash(b, t, ft, c, hp * 0.06, 110.0, false);
                }
            }
            if x.striker_hit && i > 0 {
                let (seed, t0) = (x.seed + i + 30, t0 + 170.0);
                rays(self.brush, seed, t, t0, s_air, hp * 0.32, 5, 1, 220.0);
            }
        }
        if let (Some(kind), Some(f)) = (x.fighter, &fighter) {
            self.plane(kind, f);
        }
        if let Some(s) = &striker {
            self.plane(x.striker, s);
        }
        // A burning glint on the one going down.
        for (pose, down) in [(striker, x.striker_down), (fighter, x.fighter_down)] {
            let Some(p) = pose.filter(|_| down && t >= x.t_out) else {
                continue;
            };
            let n = ((t - x.t_out) / 120.0).floor();
            if n as i64 % 2 == 0 {
                let c = self.air_at(&p);
                let t0 = x.t_out + n * 120.0;
                flash(self.brush, t, t0, c, hp * 0.07, 120.0, true);
            }
        }
        // Where it comes down: a small flash, thrown wreckage and a column of smoke rising.
        for (k, (at, t0)) in intercept_impacts(x).into_iter().enumerate() {
            let b = &mut *self.brush;
            let g = b.screen(at);
            let seed = x.seed + k as i64;
            let up = |k: f64| pt(g.x, g.y - hp * k);
            flash(b, t, t0, up(0.1), hp * 0.2, 150.0, true);
            debris(b, seed, t, t0, up(0.05), hp * 0.6, 8, INK, 1.0);
            cloud(
                b,
                Wash::Soot,
                seed + 70,
                t,
                t0,
                up(0.15),
                Cloud {
                    life: 1800.0,
                    n: 6,
                    r0: hp * 0.1,
                    r1: hp * 0.42,
                    spread: hp * 0.12,
                    drift: pt(hp * 0.15, -hp * 1.3),
                    alpha: 0.8,
                },
            );
        }
        self.intercept_label(x, t);
    }

    /// The first of the slip's spots clear of both aircraft for as long as it is up, else the one that
    /// hides least of them. `slip`: its box at a spot (left, top, right, bottom), its result told.
    fn slip_spot(&self, x: &Intercept, slip: impl Fn((f64, f64)) -> [f64; 4]) -> (f64, f64) {
        let mut flying = Vec::new();
        for i in 0..(INTERCEPT_LABEL_MS / 100.0).ceil() as i64 {
            let (striker, fighter) = intercept_poses(x, x.t_meet + i as f64 * 100.0);
            for (craft, pose) in [(Some(x.striker), striker), (x.fighter, fighter)] {
                if let (Some(craft), Some(p)) = (craft, pose) {
                    flying.push((self.air_at(&p), span(craft) * self.hex_px * 0.42, p.alpha));
                }
            }
        }
        let mut best = (SLIP_SPOTS[0], f64::INFINITY);
        for spot in SLIP_SPOTS {
            let [x0, y0, x1, y1] = slip(spot);
            let mut cost = 0.0;
            for &(at, r, alpha) in &flying {
                let w = (x1.min(at.x + r) - x0.max(at.x - r)).max(0.0);
                let h = (y1.min(at.y + r) - y0.max(at.y - r)).max(0.0);
                cost += alpha * w * h / (4.0 * r * r);
            }
            if cost < best.1 - 0.05 {
                best = (spot, cost);
            }
        }
        best.0
    }

    /// "Intercepted", with what came of it, on a vellum slip beside the meeting.
    fn intercept_label(&mut self, x: &Intercept, t: f64) {
        let dt = t - x.t_meet;
        if !(0.0..=INTERCEPT_LABEL_MS).contains(&dt) {
            return;
        }
        let r = self.hex_px;
        let c = self.brush.screen(x.meet);
        let shown = ease_out((dt / 300.0).min(1.0));
        let alpha = shown * ((INTERCEPT_LABEL_MS - dt) / 450.0).min(1.0);
        let size = js_round((r * 0.5).clamp(14.0, 22.0));
        let sub = js_round(size * 0.68).max(12.0);
        // Beside the meeting, first on the side away from the Fighter's city: the Fighter flies home past the other.
        let away = if x.meet.x >= x.base.x { 1.0 } else { -1.0 };
        // And above them both: a Fighter on the striker's upper flank flies over the meeting.
        let over = (fighter_rise(x) + 0.65 + size / r).max(1.45);
        let at =
            |(side, up): (f64, f64)| pt(c.x + away * r * side, c.y - r * (AIR_HEIGHT + over + up));
        let caption = intercept_caption(x);
        let title = if x.fighter_hit {
            "Dogfight"
        } else {
            "Intercepted"
        };
        let Some(width) = self.art.display_width(title, size) else {
            return;
        };
        // What came of it, once the exchange is over: until then the slip is no bigger than its title.
        let told = ease_out(((t - x.t_out) / 300.0).clamp(0.0, 1.0));
        let more = self.art.display_width(&caption, sub).unwrap_or(0.0) - width;
        let more = more.max(0.0);
        let tw = width + more * told;
        let pad = size * 0.55;
        let c = if self.far {
            pt(c.x, c.y - r * 1.1)
        } else {
            let half = (width + more) / 2.0 + pad;
            at(self.slip_spot(x, |spot| {
                let p = at(spot);
                let top = p.y - size * 0.9;
                [p.x - half, top, p.x + half, top + size * 1.12 + sub * 1.15]
            }))
        };
        let c = pt(c.x, c.y - (1.0 - shown) * 5.0);
        let (x0, x1) = (c.x - tw / 2.0 - pad, c.x + tw / 2.0 + pad);
        let (y0, y1) = (
            c.y - size * 0.9,
            c.y - size * 0.9 + size * 1.25 + (sub * 1.15 - size * 0.13) * told,
        );
        let slip = [pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1)];
        self.brush.polygon(&slip, VELLUM, alpha * 0.92);
        let edge = [pt(x0, y0), pt(x1, y0), pt(x1, y1), pt(x0, y1), pt(x0, y0)];
        self.brush.line(&edge, 0.75, INK, alpha * 0.55);
        self.display(title, size, INK, c, alpha);
        let ink = if intercept_bad(x) {
            RED
        } else if x.striker_down || x.fighter_down {
            GOOD
        } else {
            INK2
        };
        let c = pt(c.x, c.y + sub * 1.15);
        // The words wait until the slip has room for them.
        let words = (told * 4.0 - 3.0).max(0.0);
        self.display(&caption, sub, ink, c, alpha * words);
    }
}

/// How far above the meeting the Fighter flies while it is on the striker's tail (hexes).
fn fighter_rise(x: &Intercept) -> f64 {
    let up = |t: f64| intercept_poses(x, t).1.map_or(0.0, |f| x.meet.y - f.y) / HEX_SIZE;
    up(x.t_meet).max(up(x.t_out)).max(0.0)
}
