//! The pieces while a turn's fights play ([`crate::effects`]): units on their way, lunging and flinching, bars
//! draining as each blow lands, and the fallen standing until theirs, then toppling and fading (`unitPos`,
//! `unitShift` and `ghosts` in `render.ts` `draw`).

use std::collections::HashMap;

use legatum_client::combat_fx::{CombatPlan, FxUnits, HpKey, Pt, fx_units, hp_at};
use legatum_core::data::unit_era_tier;
use legatum_core::types::{CityId, PlayerId, UnitId};
use legatum_core::view::{CityView, PlayerView};

use super::art::{PieceArt, unit_art_slug, unit_icon};
use super::layout::{CITY_UNIT_DROP, CssCamera, FAR_HEX_PX, HEX_SIZE, Piece, Placed, token_half};
use super::units::{Badge, PIP_HALF, PipLook, UnitLook, figure_slug};
use super::{Seats, ink};
use crate::noise::js_round;

/// A painted bar takes a step this big (health points) while it drains, so a drain paints a unit a few times, not at
/// every point; it starts and ends on its true values.
const DRAIN_STEP: i32 = 4;

/// The pieces at one moment of a playback.
pub struct PieceFx {
    units: FxUnits,
    hp: HashMap<HpKey, i32>,
    wall_max: HashMap<CityId, i32>,
}

impl PieceFx {
    /// `plan` as it stands at `t` ms.
    pub fn at(plan: &CombatPlan, t: f64) -> PieceFx {
        let hp = plan.hp.iter().filter_map(|(&key, track)| {
            let v = hp_at(plan, key, t)?;
            let exact = v == track.start || track.blows.iter().any(|b| b.1 == v);
            let step = (v + DRAIN_STEP / 2) / DRAIN_STEP * DRAIN_STEP;
            Some((key, if exact { v } else { step.max(1) }))
        });
        PieceFx {
            hp: hp.collect(),
            wall_max: plan.wall_max.iter().map(|(&c, &m)| (c, m)).collect(),
            units: fx_units(plan, t),
        }
    }

    pub(super) fn unit_hp(&self, id: UnitId) -> Option<i32> {
        self.hp.get(&HpKey::Unit(id)).copied()
    }

    /// Where a unit the playback moves is (world px).
    pub(super) fn unit_at(&self, id: UnitId) -> Option<Pt> {
        self.units.pos.get(&id).copied()
    }

    /// How far a blow throws it from there (world px).
    pub(super) fn shift(&self, id: UnitId) -> Pt {
        self.units.shift.get(&id).copied().unwrap_or_default()
    }

    /// A city's (health, Walls, full Walls) as they stand now.
    pub(super) fn city(&self, c: &CityView) -> (i32, i32, i32) {
        let of = |k: HpKey| self.hp.get(&k).copied();
        let full = self.wall_max.get(&c.id).copied().unwrap_or(0);
        (
            of(HpKey::City(c.id)).unwrap_or(c.hp),
            of(HpKey::Walls(c.id)).unwrap_or(c.walls_hp),
            full.max(c.walls_max_hp),
        )
    }
}

/// A fallen unit's piece, and how far it has toppled: radians, about a point `foot` CSS px below its anchor.
pub(super) struct Toppling {
    pub placed: Placed,
    pub turn: f64,
    pub foot: f64,
}

/// The units that fell this turn: over the living ones, under the banners. A bare figure, as on the web: no health,
/// era, rank or orders.
pub(super) fn ghosts(
    fx: &PieceFx,
    view: &PlayerView,
    seats: &Seats,
    art: &PieceArt,
    cam: CssCamera,
) -> Vec<Toppling> {
    let hex_px = HEX_SIZE * cam.zoom;
    let far = hex_px < FAR_HEX_PX;
    let tw = if far { PIP_HALF } else { token_half(hex_px) };
    let mut out = Vec::new();
    for g in &fx.units.ghosts {
        let mut p = cam.at(Pt::new(g.x, g.y));
        if p.x < -60.0 || p.x > cam.w + 60.0 || p.y < -60.0 || p.y > cam.h + 60.0 || g.alpha <= 0.0
        {
            continue;
        }
        if !far && view.cities.iter().any(|c| c.pos == g.unit.pos) {
            p.y += hex_px * CITY_UNIT_DROP;
        }
        p.y += g.sink * cam.zoom;
        let u = &g.unit;
        let faction = seats.player_faction(u.owner);
        let barbarian = u.owner == PlayerId::BARBARIAN;
        let color = seats.color(u.owner).rgb;
        let ink = seats.ink(u.owner).rgb;
        let piece = if far {
            Piece::Pip(PipLook {
                slug: unit_art_slug(u.kind, if barbarian { None } else { faction }),
                color: if barbarian {
                    ink::atlas::BARB_BLOOD.rgb
                } else {
                    color
                },
                ink,
                faction,
                barbarian,
                military: u.military,
                rank: 0,
                hp: 100,
                strength: None,
            })
        } else {
            Piece::Unit(UnitLook {
                q2: js_round(tw * 2.0) as u32,
                slug: figure_slug(art, u.kind, faction, barbarian),
                icon: unit_icon(u.kind, faction),
                color: if barbarian {
                    ink::atlas::BARB_INK.rgb
                } else {
                    color
                },
                ink,
                faction,
                owner: u.owner.0,
                barbarian,
                military: false,
                era: unit_era_tier(u.kind),
                hp: 100,
                rank: 0,
                fortified: false,
                badge: Badge::None,
                strength: None,
                stack: 0,
                embarked: false,
            })
        };
        out.push(Toppling {
            placed: Placed {
                piece,
                x: p.x,
                y: p.y,
                alpha: g.alpha as f32,
                snap_css: false,
            },
            turn: g.tilt,
            foot: tw,
        });
    }
    out
}
