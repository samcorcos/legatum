//! Deterministic stress & invariant test suite for `crates/render`:
//! - Extreme zoom levels (min/max/fractional/sub-pixel and degenerate non-positive/NaN/Inf).
//! - Weird & degenerate viewport sizes (0x0, 1x1, thin strips, 320x568 iPhone SE, 1000x600,
//!   1440x900, 3840x2160, 5120x1080 ultra-wide) across multiple DPRs.
//! - Camera pan/clamp/wrap at map corners and far beyond map bounds.
//! - All map lenses & overlays (Settle, Yields, reach, route, pending lines, air rings/labels,
//!   air targets, tile pickers, campaign arrows/rings, barbarian camps, hover, advisor, shot).
//! - Fog-of-war, unmet empires, all-unexplored maps, all eras, dense late-game cities/units/
//!   aircraft/borders/battles, combat playback effects, and rapid turn-to-turn state transitions.
//!
//! Asserts zero panics, zero NaN/Inf coordinates or transforms, and deterministic output hashes
//! across repeated renders. Also hosts an `#[ignore]`d dense late-game CPU microbenchmark that
//! prints per-frame timings and exact output hashes for before/after verification.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use legatum_client::combat_fx::{battle_cues, build_combat_plan, cues_at, seen_events};
use legatum_client::lens::yield_tiles;
use legatum_client::marks::{OrderMark, StrengthMark, TagTone, TargetTag, UnitMark};
use legatum_core::hex::Hex;
use legatum_core::settlement::SiteBand;
use legatum_core::types::{Faction, PlayerId, StandingOrder, TeamId, Terrain, UnitId, UnitKind};
use legatum_core::view::PlayerView;
use legatum_render::camera::ZoomLimits;
use legatum_render::effects::FxFrame;
use legatum_render::minimap::{Layout as MiniLayout, MiniMarks, Minimap};
use legatum_render::overlay::{
    AirMarks, AirRingMark, AirTarget, CampMark, CampaignArrow, ConfirmMark, HoverMark,
    ImproveMarks, Marks, Overlay, PendingLine, Pickers, PlaceMarks, PriceMark, Route, RouteStep,
    SettleMark, YieldTile, camp_marks,
};
use legatum_render::pieces::{Focus, PieceFx, Placed, Seats, SpriteQuad};
use legatum_render::terrain::TerrainPainter;
use legatum_render::{Camera, Chunks, Effects, Headless, Mesh, Pieces, build, build_with, geom};
use serde_json::json;

const VIEWPORTS: [(f32, f32); 11] = [
    (0.0, 0.0),
    (1.0, 1.0),
    (1.0, 900.0),
    (1440.0, 1.0),
    (320.0, 568.0),
    (390.0, 844.0),
    (1000.0, 600.0),
    (1440.0, 900.0),
    (3840.0, 2160.0),
    (5120.0, 1080.0),
    (320.0, 2400.0),
];

const VALID_ZOOMS: [f32; 11] = [
    0.05,
    0.28,
    0.333_333_34,
    0.45,
    0.611_111_1,
    0.999_999_9,
    1.2,
    1.372_819,
    2.4,
    7.2,
    200.0,
];

const DEGENERATE_ZOOMS: [f32; 5] = [0.0, -0.0, -1.5, f32::NAN, f32::INFINITY];

struct Hasher(u64);

impl Hasher {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        let bits = if v == 0.0 { 0u32 } else { v.to_bits() };
        self.u32(bits);
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn assert_finite_mesh(mesh: &Mesh, ctx: &str) {
    for (i, v) in mesh.vertices.iter().enumerate() {
        assert!(
            v.pos[0].is_finite() && v.pos[1].is_finite(),
            "{ctx}: non-finite vertex[{i}].pos = {:?}",
            v.pos
        );
        assert!(
            v.uv[0].is_finite() && v.uv[1].is_finite(),
            "{ctx}: non-finite vertex[{i}].uv = {:?}",
            v.uv
        );
    }
    let n = mesh.vertices.len() as u32;
    for (i, &idx) in mesh.indices.iter().enumerate() {
        assert!(idx < n, "{ctx}: index[{i}] = {idx} out of bounds ({n})");
    }
}

fn assert_finite_quads(quads: &[SpriteQuad], ctx: &str) {
    for (i, q) in quads.iter().enumerate() {
        assert!(
            q.rect.iter().all(|v| v.is_finite()),
            "{ctx}: non-finite quad[{i}].rect = {:?}",
            q.rect
        );
        assert!(
            q.uv.iter().all(|v| v.is_finite())
                && q.uv[0] >= 0.0
                && q.uv[0] <= q.uv[2]
                && q.uv[2] <= 1.0
                && q.uv[1] >= 0.0
                && q.uv[1] <= q.uv[3]
                && q.uv[3] <= 1.0,
            "{ctx}: invalid quad[{i}].uv = {:?}",
            q.uv
        );
        assert!(
            q.alpha.is_finite() && (0.0..=1.0).contains(&q.alpha),
            "{ctx}: invalid quad[{i}].alpha = {}",
            q.alpha
        );
        if let Some((pt, ang)) = q.turn {
            assert!(
                pt[0].is_finite() && pt[1].is_finite() && ang.is_finite(),
                "{ctx}: non-finite quad[{i}].turn = ({pt:?}, {ang})"
            );
        }
        assert!(
            q.pixels.width() > 0 && q.pixels.height() > 0,
            "{ctx}: empty quad[{i}] pixmap"
        );
    }
}

fn assert_finite_placed(placed: &[Placed], ctx: &str) {
    for (i, p) in placed.iter().enumerate() {
        assert!(
            p.x.is_finite() && p.y.is_finite(),
            "{ctx}: non-finite placed[{i}] pos = ({}, {})",
            p.x,
            p.y
        );
        assert!(
            p.alpha.is_finite() && (0.0..=1.0).contains(&p.alpha),
            "{ctx}: invalid placed[{i}].alpha = {}",
            p.alpha
        );
    }
}

fn assert_finite_fx(frame: &FxFrame, ctx: &str) {
    assert_finite_mesh(&frame.mesh, ctx);
    let n = frame.mesh.indices.len() as u32;
    for (i, (pm, range)) in frame.runs.iter().enumerate() {
        assert!(
            pm.width() > 0 && pm.height() > 0,
            "{ctx}: empty fx run[{i}] pixmap"
        );
        assert!(
            range.start <= range.end && range.end <= n,
            "{ctx}: invalid fx run[{i}] range {range:?} (indices {n})"
        );
    }
}

fn hash_mesh(mesh: &Mesh) -> u64 {
    let mut h = Hasher::new();
    h.u64(mesh.vertices.len() as u64);
    for v in &mesh.vertices {
        h.f32(v.pos[0]);
        h.f32(v.pos[1]);
        h.bytes(&v.color);
        h.f32(v.uv[0]);
        h.f32(v.uv[1]);
        h.bytes(&v.style);
    }
    h.u64(mesh.indices.len() as u64);
    for &i in &mesh.indices {
        h.u32(i);
    }
    h.finish()
}

fn hash_quads(quads: &[SpriteQuad]) -> u64 {
    let mut h = Hasher::new();
    h.u64(quads.len() as u64);
    for q in quads {
        for v in q.rect {
            h.f32(v);
        }
        if q.uv != [0.0, 0.0, 1.0, 1.0] {
            for v in q.uv {
                h.f32(v);
            }
        }
        h.f32(q.alpha);
        if let Some((pt, ang)) = q.turn {
            h.u32(1);
            h.f32(pt[0]);
            h.f32(pt[1]);
            h.f32(ang);
        } else {
            h.u32(0);
        }
        h.u32(q.pixels.width());
        h.u32(q.pixels.height());
        h.bytes(q.pixels.data());
    }
    h.finish()
}

fn hash_fx(frame: &FxFrame) -> u64 {
    let mut h = Hasher::new();
    h.u64(hash_mesh(&frame.mesh));
    h.u64(frame.runs.len() as u64);
    for (pm, r) in &frame.runs {
        h.u32(r.start);
        h.u32(r.end);
        h.u32(pm.width());
        h.u32(pm.height());
        h.bytes(pm.data());
    }
    h.finish()
}

fn hash_pixmap(pm: &tiny_skia::Pixmap) -> u64 {
    let mut h = Hasher::new();
    h.u32(pm.width());
    h.u32(pm.height());
    h.bytes(pm.data());
    h.finish()
}

/// A realistic dense late-game view built from `p892-sea-rect-t141-air`:
/// multi-era empires (8 players in this save), dozens of cities (walled, Constantinople, hurt,
/// exposed, razing, fogged), 160+ units with multi-unit stacks, embarked, fortified, promoted,
/// barbarian, and aircraft wings. Used directly by `benchmark_dense_lategame_hot_paths` to keep
/// baseline hashes stable; see [`all_eras_dense_view`] for guaranteed visible cities across all
/// nine eras (`1..=9`).
fn dense_lategame_view() -> PlayerView {
    let mut v = common::view("p892-sea-rect-t141-air");
    let (w, h) = (v.width, v.height);

    // Assign distinct eras 1..=N across the save's players (8 in this fixture).
    for (i, p) in v.players.iter_mut().enumerate() {
        p.era = ((i % 9) + 1) as u8;
    }

    // Collect explored land tiles away from existing cities for additional dense cities & units.
    let existing_cities: Vec<Hex> = v.cities.iter().map(|c| c.pos).collect();
    let mut land_hexes: Vec<Hex> = Vec::new();
    let mut coast_hexes: Vec<Hex> = Vec::new();
    for r in 1..h - 1 {
        for c in 1..w - 1 {
            let t = &v.tiles[(r * w + c) as usize];
            if !t.explored {
                continue;
            }
            let hex = Hex::from_offset(c, r);
            match t.terrain {
                Some(Terrain::Grassland | Terrain::Plains | Terrain::Hills | Terrain::Forest) => {
                    land_hexes.push(hex);
                }
                Some(Terrain::Coast) => coast_hexes.push(hex),
                _ => {}
            }
        }
    }

    // Add extra cities (with varied states: walled, Constantinople, hurt, exposed, razing).
    if let Some(template) = v.cities.first().cloned() {
        let mut next_id = v.cities.iter().map(|c| c.id.0).max().unwrap_or(100) + 1;
        let player_ids: Vec<PlayerId> = v.players.iter().map(|p| p.id).collect();
        let mut placed = existing_cities;
        for (k, &hex) in land_hexes.iter().step_by(9).enumerate() {
            if v.cities.len() >= 36 {
                break;
            }
            if placed.iter().any(|&p| p.distance(hex) < 3) {
                continue;
            }
            placed.push(hex);
            let mut c = template.clone();
            c.id = legatum_core::types::CityId(next_id);
            next_id += 1;
            c.name = format!("Metropolis {k}");
            c.owner = player_ids[k % player_ids.len()];
            c.pos = hex;
            c.population = 3 + (k as i32 % 14);
            c.visible = k % 5 != 0;
            c.walls = k % 3 != 0;
            c.walls_level = ((k % 5) + 1) as u8;
            c.walls_upgrades = (k % 6) as u8;
            c.walls_max_hp = if c.walls { 150 } else { 0 };
            c.walls_hp = if c.walls {
                if k.is_multiple_of(4) { 60 } else { 150 }
            } else {
                0
            };
            c.constantinople_walls = k == 2;
            c.hp = match k % 6 {
                0 => 0,
                1 => 45,
                _ => c.max_hp,
            };
            c.razing = k.is_multiple_of(11) && c.owner != v.me;
            c.original_capital = k.is_multiple_of(7);
            if c.owner != v.me {
                c.detail = None;
            }
            v.cities.push(c);
        }
    }

    // Add dense units including 2-unit and 3-unit stacks, barbarians, embarked, fortified, wounded.
    if let Some(template) = v.units.first().cloned() {
        let mut next_id = v.units.iter().map(|u| u.id.0).max().unwrap_or(500) + 1;
        let mut owners: Vec<PlayerId> = v.players.iter().map(|p| p.id).collect();
        owners.push(PlayerId::BARBARIAN);
        let kinds = [
            UnitKind::Spearman,
            UnitKind::Archer,
            UnitKind::Horseman,
            UnitKind::Pikeman,
            UnitKind::Crossbowman,
            UnitKind::Knight,
            UnitKind::Musketman,
            UnitKind::Rifleman,
            UnitKind::FieldCannon,
            UnitKind::Artillery,
            UnitKind::Infantry,
            UnitKind::Tank,
            UnitKind::Scout,
            UnitKind::Settler,
        ];
        for (k, &hex) in land_hexes.iter().step_by(3).enumerate() {
            if v.units.len() >= 180 {
                break;
            }
            let stack_n = if k.is_multiple_of(9) {
                3
            } else if k.is_multiple_of(4) {
                2
            } else {
                1
            };
            for s in 0..stack_n {
                let mut u = template.clone();
                u.id = UnitId(next_id);
                next_id += 1;
                u.pos = hex;
                u.owner = owners[(k + s) % owners.len()];
                u.kind = kinds[(k + s) % kinds.len()];
                u.military = u.kind != UnitKind::Settler;
                u.hp = if (k + s).is_multiple_of(3) { 55 } else { 100 };
                u.level = ((k + s) % 7) as u8;
                u.fortify = i32::from((k + s).is_multiple_of(5));
                u.standing_order = match (k + s) % 6 {
                    0 => Some(StandingOrder::Heal),
                    1 => Some(StandingOrder::Sleep),
                    2 => Some(StandingOrder::AutoFire),
                    _ => None,
                };
                v.units.push(u);
            }
        }
        for (k, &hex) in coast_hexes.iter().take(12).enumerate() {
            let mut u = template.clone();
            u.id = UnitId(next_id);
            next_id += 1;
            u.pos = hex;
            u.owner = owners[k % owners.len()];
            u.kind = UnitKind::Infantry;
            u.military = true;
            u.hp = 80;
            v.units.push(u);
        }
    }

    v
}

/// Extends [`dense_lategame_view`] with a 9th empire in Era 9 and ensures every era `1..=9` owns
/// at least one visible city on an explored, visible tile so all 9 city-art eras are rendered.
fn all_eras_dense_view() -> PlayerView {
    let mut v = dense_lategame_view();
    if v.players.len() < 9
        && let Some(mut extra) = v.players.last().cloned()
    {
        let next_id = v.players.iter().map(|p| p.id.0).max().unwrap_or(0) + 1;
        let next_team = v.players.iter().map(|p| p.team.0).max().unwrap_or(0) + 1;
        let used: Vec<Faction> = v.players.iter().map(|p| p.faction).collect();
        let free_faction = Faction::ALL
            .iter()
            .copied()
            .find(|f| !used.contains(f))
            .unwrap_or(extra.faction);
        extra.id = PlayerId(next_id);
        extra.team = TeamId(next_team);
        extra.name = "Era Nine Empire".into();
        extra.faction = free_faction;
        extra.alive = true;
        extra.era = 9;
        v.players.push(extra);
        if !v.diplomacy.met.is_empty() && !v.diplomacy.met.contains(&TeamId(next_team)) {
            v.diplomacy.met.push(TeamId(next_team));
        }
    }
    for (i, p) in v.players.iter_mut().enumerate() {
        p.era = ((i % 9) + 1) as u8;
    }

    let era_players: Vec<(u8, PlayerId)> = (1u8..=9)
        .map(|era| {
            let pid = v
                .players
                .iter()
                .find(|p| p.era == era)
                .expect("player for every era 1..=9")
                .id;
            (era, pid)
        })
        .collect();
    for (era, pid) in era_players {
        if v.cities.iter().any(|c| c.visible && c.owner == pid) {
            continue;
        }
        if let Some(c) = v.cities.iter_mut().find(|c| c.owner == pid) {
            c.visible = true;
        } else {
            // Reassign a non-me city from an owner that already has at least 2 visible cities so
            // no other era loses its visible city.
            let candidate_idx = v.cities.iter().enumerate().rev().find_map(|(idx, c)| {
                if c.owner == v.me || c.owner == pid {
                    return None;
                }
                let vis_count = v
                    .cities
                    .iter()
                    .filter(|other| other.visible && other.owner == c.owner)
                    .count();
                (vis_count >= 2).then_some(idx)
            });
            let idx = candidate_idx.expect("donor city for missing era");
            let c = &mut v.cities[idx];
            c.owner = pid;
            c.visible = true;
            c.detail = None;
            c.name = format!("Era {era} Citadel");
        }
    }

    let w = v.width;
    let visible_city_hexes: Vec<Hex> = v
        .cities
        .iter()
        .filter(|c| c.visible)
        .map(|c| c.pos)
        .collect();
    for hex in visible_city_hexes {
        let (col, row) = hex.to_offset();
        let tile = &mut v.tiles[(row * w + col) as usize];
        tile.explored = true;
        tile.visible = true;
    }

    v
}

/// Build a maximally populated `Marks` exercising every overlay & lens layer at once.
fn full_marks(view: &PlayerView) -> Marks {
    let (w, h) = (view.width, view.height);
    let anchor = view
        .cities
        .iter()
        .find(|c| c.owner == view.me)
        .map(|c| c.pos)
        .unwrap_or_else(|| Hex::from_offset(w / 2, h / 2));
    let (ac, ar) = anchor.to_offset();
    let offset =
        |dc: i32, dr: i32| Hex::from_offset((ac + dc).clamp(0, w - 1), (ar + dr).clamp(0, h - 1));

    let bands = [
        SiteBand::Poor,
        SiteBand::Fair,
        SiteBand::Good,
        SiteBand::Great,
        SiteBand::Exceptional,
    ];
    let mut settle = Vec::new();
    for (idx, dr) in (-5..=5).enumerate() {
        for dc in -5..=5 {
            let hex = offset(dc, dr);
            let k = idx * 11 + (dc + 5) as usize;
            settle.push(SettleMark {
                hex,
                band: bands[k % bands.len()],
                rank: match k {
                    0 => Some(1),
                    1 => Some(2),
                    2 => Some(3),
                    _ => None,
                },
                colonia: k == 0 || k == 7,
                faded: k.is_multiple_of(4),
            });
        }
    }

    let mut yields: Vec<YieldTile> = yield_tiles(view);
    if let Some(first) = yields.first_mut() {
        // Exercise collapsed >= 5 stacks with numerals.
        first.yields.food = 6;
        first.yields.production = 5;
        first.yields.gold = 8;
        first.yields.science = 5;
    }

    let mut reach = Vec::new();
    for dr in -3..=3 {
        for dc in -3..=3 {
            let hex = offset(dc, dr);
            if hex.distance(anchor) <= 3 {
                reach.push(hex);
            }
        }
    }

    let route = Route {
        from: anchor,
        steps: vec![
            RouteStep {
                hex: offset(1, 0),
                turn: 1,
                ends_turn: false,
            },
            RouteStep {
                hex: offset(2, 0),
                turn: 1,
                ends_turn: true,
            },
            RouteStep {
                hex: offset(3, 1),
                turn: 2,
                ends_turn: true,
            },
            RouteStep {
                hex: offset(4, 2),
                turn: 3,
                ends_turn: true,
            },
        ],
        attack: true,
        confirm: true,
    };

    let pending: Vec<PendingLine> = (0..12)
        .map(|i| PendingLine {
            from: offset(i % 5 - 2, i / 5 - 1),
            to: offset(i % 5 + 1, i / 5 + 1),
            attack: i % 2 == 0,
        })
        .collect();

    let air = AirMarks {
        center: anchor,
        size: (w, h),
        rings: vec![
            AirRingMark {
                radius: 8,
                guard: false,
            },
            AirRingMark {
                radius: 5,
                guard: true,
            },
        ],
        candidates: vec![offset(2, 1), offset(3, -1), offset(-2, 2)],
        hot: Some(offset(2, 1)),
        attack: true,
        colour: [42, 130, 140, 255],
        labels: vec![
            "Bomber strikes 8 tiles".into(),
            "Fighter guards 5 tiles".into(),
        ],
        raised: true,
    };

    let pickers = Pickers {
        colour: [42, 130, 140, 255],
        size: (w, h),
        improve: Some(ImproveMarks {
            candidates: vec![offset(1, 1), offset(1, -1)],
            building: vec![offset(-1, 1)],
            sites: vec![offset(2, -1)],
            hover: Some(offset(1, 1)),
            pick: Some(offset(1, -1)),
        }),
        place: Some(PlaceMarks {
            candidates: vec![offset(-2, -1), offset(-1, -2)],
            hover: Some(offset(-2, -1)),
            prices: Some(vec![
                PriceMark {
                    tile: offset(-2, -1),
                    price: 45,
                    affordable: true,
                },
                PriceMark {
                    tile: offset(-1, -2),
                    price: 120,
                    affordable: false,
                },
            ]),
            mark: Some(ConfirmMark {
                tile: offset(-2, -1),
                ok: true,
            }),
        }),
        buys: vec![PriceMark {
            tile: offset(0, 2),
            price: 60,
            affordable: true,
        }],
    };

    let mut camps = camp_marks(view);
    if camps.is_empty() {
        camps.push(CampMark {
            hex: offset(-3, 2),
            visible: true,
        });
        camps.push(CampMark {
            hex: offset(4, -2),
            visible: false,
        });
    }

    let badges: Vec<UnitMark> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me)
        .take(12)
        .enumerate()
        .map(|(i, u)| UnitMark {
            unit: u.id,
            mark: match i % 5 {
                0 => OrderMark::Move,
                1 => OrderMark::Ranged,
                2 => OrderMark::Upgrade,
                3 => OrderMark::Campaign,
                _ => OrderMark::Invalid,
            },
        })
        .collect();

    let strength: Vec<StrengthMark> = view
        .units
        .iter()
        .filter(|u| u.owner != view.me)
        .take(10)
        .enumerate()
        .map(|(i, u)| StrengthMark {
            unit: u.id,
            theirs: 24 + i as i32 * 3,
            yours: 30,
            neutral: i.is_multiple_of(4),
        })
        .collect();

    let tags: Vec<TargetTag> = view
        .units
        .iter()
        .filter(|u| u.owner != view.me)
        .take(6)
        .enumerate()
        .map(|(i, u)| TargetTag {
            hex: u.pos,
            text: format!("\u{2212}{}", 18 + i * 7),
            tone: match i % 4 {
                0 => TagTone::Hit,
                1 => TagTone::Kill,
                2 => TagTone::Loss,
                _ => TagTone::Stopped,
            },
        })
        .collect();

    Marks {
        selected: Some(anchor),
        reach,
        reach_from: Some(anchor),
        route: Some(route),
        pending,
        advisor: Some(offset(2, 2)),
        air: Some(air),
        coverage: vec![(anchor, 1), (offset(1, 0), 2)],
        campaigns: vec![offset(5, 0), offset(-4, -3)],
        camps,
        settle,
        yields,
        shot: Some(offset(2, -2)),
        badges,
        strength,
        tags,
        hover: Some(HoverMark {
            hex: offset(1, 0),
            select: Some([42, 130, 140, 255]),
        }),
        pickers: Some(pickers),
        campaign_arrows: vec![
            CampaignArrow {
                from: vec![offset(-3, 0), offset(-2, 1)],
                to: offset(4, 1),
                label: "Campaign against Bern".into(),
                tag: "Advancing".into(),
            },
            // Very long cross-map campaign arrow (stress tests pixmap bounds).
            CampaignArrow {
                from: vec![Hex::from_offset(1, 1)],
                to: Hex::from_offset(w - 2, h - 2),
                label: "Long March".into(),
                tag: "Marching".into(),
            },
        ],
        air_targets: vec![
            AirTarget {
                hex: offset(3, 2),
                strike: true,
            },
            AirTarget {
                hex: offset(-3, -2),
                strike: false,
            },
        ],
    }
}

/// Build a dense `CombatPlan` + cues from the `dense_lategame_view` units and cities.
fn dense_combat_events(view: &PlayerView) -> serde_json::Value {
    let my_units: Vec<_> = view.units.iter().filter(|u| u.owner == view.me).collect();
    let enemy_units: Vec<_> = view.units.iter().filter(|u| u.owner != view.me).collect();
    let enemy_cities: Vec<_> = view.cities.iter().filter(|c| c.owner != view.me).collect();
    let mut events = Vec::new();
    for i in 0..my_units.len().min(enemy_units.len()).min(12) {
        let a = my_units[i];
        let d = enemy_units[i];
        let dmg_def = if i.is_multiple_of(3) { d.hp } else { 35 };
        let dmg_atk = if i.is_multiple_of(2) { 15 } else { 0 };
        events.push(json!({
            "type": "Battle",
            "at": { "q": d.pos.q, "r": d.pos.r },
            "attacker": a.id.0,
            "attacker_at": { "q": a.pos.q, "r": a.pos.r },
            "attacker_owner": a.owner.0,
            "attacker_hp_after": (a.hp - dmg_atk).max(1),
            "attacker_roll": 100,
            "attacker_strength": { "parts": [], "total": 25 },
            "damage_to_attacker": dmg_atk,
            "damage_to_defender": dmg_def,
            "defender": {
                "kind": "Unit",
                "owner": d.owner.0,
                "unit": d.id.0,
                "unit_kind": d.kind,
            },
            "defender_hp_after": (d.hp - dmg_def).max(0),
            "defender_roll": 100,
            "defender_strength": { "parts": [], "total": 20 },
            "meeting": false,
            "ranged": i % 2 == 1,
        }));
    }
    if let (Some(a), Some(c)) = (my_units.first(), enemy_cities.first()) {
        events.push(json!({
            "type": "Battle",
            "at": { "q": c.pos.q, "r": c.pos.r },
            "attacker": a.id.0,
            "attacker_at": { "q": a.pos.q, "r": a.pos.r },
            "attacker_owner": a.owner.0,
            "attacker_hp_after": a.hp,
            "attacker_roll": 100,
            "attacker_strength": { "parts": [], "total": 30 },
            "damage_to_attacker": 0,
            "damage_to_defender": 40,
            "defender": {
                "kind": "City",
                "owner": c.owner.0,
                "city": c.id.0,
                "walls_damage": 30,
            },
            "defender_hp_after": (c.hp - 40).max(0),
            "defender_roll": 100,
            "defender_strength": { "parts": [], "total": 25 },
            "meeting": false,
            "ranged": true,
        }));
    }
    serde_json::Value::Array(events)
}

#[test]
fn camera_and_minimap_extreme_zoom_viewport_and_pan_invariants() {
    let view = Arc::new(dense_lategame_view());
    let (mw, mh) = (view.width, view.height);
    let [bx0, by0, bx1, by1] = geom::map_bounds(mw, mh);
    let edge_centers = [
        [bx0, by0],
        [bx1, by0],
        [bx0, by1],
        [bx1, by1],
        [-1e5, -1e5],
        [1e5, 1e5],
        [0.0, 0.0],
    ];

    for (vw, vh) in VIEWPORTS {
        for dpr in [1.0f64, 1.5, 2.0, 3.0] {
            let limits = ZoomLimits::of(mw, mh, vw, vh, dpr);
            assert!(
                limits.min.is_finite() && limits.max.is_finite() && limits.min <= limits.max,
                "invalid ZoomLimits {limits:?} for {vw}x{vh}@{dpr}"
            );
            let fit = Camera::fit(mw, mh, vw, vh);
            assert!(
                fit.center[0].is_finite() && fit.center[1].is_finite() && fit.zoom.is_finite(),
                "non-finite Camera::fit {fit:?} for {vw}x{vh}"
            );

            for &zoom in VALID_ZOOMS.iter().chain(DEGENERATE_ZOOMS.iter()) {
                for &center in &edge_centers {
                    let mut cam = Camera { center, zoom };
                    let m = cam.matrix(vw, vh);
                    for col in m {
                        for v in col {
                            assert!(
                                v.is_finite(),
                                "non-finite matrix for cam={cam:?} vp={vw}x{vh}: {m:?}"
                            );
                        }
                    }
                    let wpt = cam.screen_to_world(vw * 0.5, vh * 0.5, vw, vh);
                    assert!(
                        wpt[0].is_finite() && wpt[1].is_finite(),
                        "non-finite screen_to_world for cam={cam:?} vp={vw}x{vh}"
                    );
                    let spt = cam.world_to_screen(center[0], center[1], vw, vh);
                    assert!(
                        spt[0].is_finite() && spt[1].is_finite(),
                        "non-finite world_to_screen for cam={cam:?} vp={vw}x{vh}"
                    );
                    let _ = cam.hex_at(vw * 0.25, vh * 0.75, vw, vh);
                    cam.pan_by(120.0, -80.0);
                    cam.zoom_at(1.25, [vw * 0.5, vh * 0.5], [vw, vh], limits);
                    cam.keep_on_map(mw, mh, vw, vh);
                    assert!(
                        cam.center[0].is_finite()
                            && cam.center[1].is_finite()
                            && cam.zoom.is_finite(),
                        "non-finite camera after pan/zoom/clamp: {cam:?} vp={vw}x{vh}"
                    );
                }
            }
        }
    }

    // Minimap across degenerate & normal sizes and DPRs + determinism check.
    let mini_marks = MiniMarks {
        alarms: view
            .cities
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, c)| (c.id, i.is_multiple_of(2)))
            .collect(),
        viewport: Some([(bx0 + bx1) * 0.5, (by0 + by1) * 0.5, 900.0, 600.0]),
    };
    for (max_w, max_h, dpr) in [
        (0.0f32, 0.0f32, 1.0f32),
        (1.0, 1.0, 1.0),
        (1.0, 200.0, 2.0),
        (200.0, 1.0, 2.0),
        (220.0, 140.0, 0.0),
        (220.0, 140.0, -1.0),
        (220.0, 140.0, f32::NAN),
        (220.0, 140.0, 1.0),
        (320.0, 200.0, 2.0),
    ] {
        let layout = MiniLayout::fit(mw, mh, max_w, max_h);
        assert!(
            layout.scale.is_finite() && layout.w.is_finite() && layout.h.is_finite(),
            "non-finite MiniLayout {layout:?}"
        );
        let world = layout.to_world(max_w * 0.5, max_h * 0.5);
        assert!(
            world[0].is_finite() && world[1].is_finite(),
            "non-finite MiniLayout::to_world {world:?}"
        );
        if let Some(mm) = Minimap::new(view.clone(), max_w, max_h, dpr) {
            let a = mm.draw(&mini_marks);
            let b = mm.draw(&mini_marks);
            assert_eq!(
                hash_pixmap(&a),
                hash_pixmap(&b),
                "minimap draw non-deterministic at {max_w}x{max_h}@{dpr}"
            );
        }
    }
}

#[test]
fn overlay_all_lenses_marks_and_extreme_zoom_invariants() {
    let art = common::art();
    let view = dense_lategame_view();
    let marks = full_marks(&view);
    let center = geom::hex_center(marks.selected.unwrap());

    for dpr in [1.0, 2.0] {
        let mut ov = Overlay::new(Some(art.clone()), dpr);
        ov.set(marks.clone());

        for &zoom in VALID_ZOOMS.iter().chain(DEGENERATE_ZOOMS.iter()) {
            let (mesh, quads) = ov.build(zoom);
            let ctx = format!("overlay zoom={zoom} dpr={dpr}");
            assert_finite_mesh(&mesh, &ctx);
            assert_finite_quads(&quads, &ctx);
            if let Some((top_mesh, top_quads)) = ov.top() {
                assert_finite_mesh(&top_mesh, &format!("{ctx} top"));
                assert_finite_quads(&top_quads, &format!("{ctx} top"));
            }

            // Determinism check against a fresh Overlay at the same zoom.
            if zoom.is_finite() && zoom > 0.0 {
                let mut fresh = Overlay::new(Some(art.clone()), dpr);
                fresh.set(marks.clone());
                let (m2, q2) = fresh.build(zoom);
                assert_eq!(hash_mesh(&mesh), hash_mesh(&m2), "{ctx}: mesh determinism");
                assert_eq!(
                    hash_quads(&quads),
                    hash_quads(&q2),
                    "{ctx}: quads determinism"
                );
            }
        }

        // Ring labels across all viewports (including 0x0 and 1x1) and zooms.
        let avoid = [
            (0.0, 0.0, 1000.0, 56.0),
            (200.0, 140.0, 180.0, 48.0),
            (680.0, 320.0, 280.0, 260.0),
        ];
        for (vw, vh) in VIEWPORTS {
            for &zoom in &[0.0f32, f32::NAN, 0.28, 0.6, 1.2, 4.8] {
                let cam = Camera { center, zoom };
                let labels = ov.ring_labels(&cam, vw, vh, &avoid);
                assert_finite_quads(
                    &labels,
                    &format!("ring_labels vp={vw}x{vh} zoom={zoom} dpr={dpr}"),
                );
            }
        }
    }
}

#[test]
fn dense_lategame_fog_unmet_all_eras_and_combat_fx_invariants() {
    let art = common::art();
    let dense = all_eras_dense_view();
    // Explicitly assert that visible cities span every single era (1..=9).
    let visible_city_eras: BTreeSet<u8> = dense
        .cities
        .iter()
        .filter(|c| c.visible)
        .filter_map(|c| {
            dense
                .players
                .iter()
                .find(|p| p.id == c.owner)
                .map(|p| p.era)
        })
        .collect();
    assert_eq!(
        visible_city_eras,
        (1u8..=9).collect(),
        "visible cities must cover all 9 eras (1..=9)"
    );

    let marks = full_marks(&dense);
    let focus = Focus::of_marks(&marks);
    let city_center = geom::hex_center(dense.cities[0].pos);
    let wings: Vec<_> = dense
        .cities
        .iter()
        .filter(|c| c.owner == dense.me)
        .take(3)
        .map(|c| (c.id, "mark-move".to_string()))
        .collect();

    // Variant 1: Dense late-game (all eras, dense cities/units/aircraft).
    // Variant 2: All other empires unmet (hidden peoples, dashed grey borders, "?" glyphs).
    let mut unmet = dense.clone();
    unmet.diplomacy.met.clear();
    // Variant 3: All tiles unexplored (pure fog-of-war / parchment veil).
    let mut unexplored = dense.clone();
    for t in unexplored.tiles.iter_mut() {
        t.explored = false;
        t.visible = false;
        t.terrain = None;
        t.owner = None;
        t.river = 0;
        t.road = 0;
        t.improvement = None;
        t.resource = None;
        t.wonder = None;
        t.landmark = None;
    }
    unexplored.cities.clear();
    unexplored.units.clear();

    // Verify flat scene::build and build_with across all three views.
    for (name, view) in [
        ("dense", &dense),
        ("unmet", &unmet),
        ("unexplored", &unexplored),
    ] {
        let m1 = build(view);
        let m2 = build(view);
        assert_finite_mesh(&m1, &format!("scene::build {name}"));
        assert_eq!(
            hash_mesh(&m1),
            hash_mesh(&m2),
            "scene::build non-deterministic for {name}"
        );
        let painted = build_with(view, true);
        assert_finite_mesh(&painted, &format!("scene::build_with(painted) {name}"));
    }

    // Combat playback plan & cues.
    let raw_events = dense_combat_events(&dense);
    let events = seen_events(&raw_events);
    let plan = build_combat_plan(&events, Some(&dense), &dense, false);
    let raw_cues = battle_cues(&events, &dense);

    for (name, view) in [
        ("dense", &dense),
        ("unmet", &unmet),
        ("unexplored", &unexplored),
    ] {
        let mut pieces = Pieces::new(art.clone(), 2.0, false);
        pieces.update(view);
        pieces.set_focus(focus.clone());
        pieces.set_air(view.aircraft.first().map(|a| a.id), wings.clone());

        let mut chunks = Chunks::new(view, art.clone(), 1.0, false);
        let mut effects = Effects::new(art.clone(), 2.0);
        let seats = Seats::of(view);

        // Sweep viewports & zooms (including degenerate ones).
        for (vw, vh) in VIEWPORTS {
            for &zoom in &[0.0f32, -1.0, f32::NAN, 0.1, 0.42, 0.611_111_1, 1.2, 4.8] {
                let cam = Camera {
                    center: city_center,
                    zoom,
                };
                let ctx = format!("{name} vp={vw}x{vh} zoom={zoom}");
                let placed = pieces.placed(&cam, vw, vh);
                assert_finite_placed(&placed, &ctx);
                let (quads, tags) = pieces.visible_layers(&cam, vw, vh);
                assert_finite_quads(&quads, &ctx);
                assert_finite_quads(&tags, &format!("{ctx} tags"));

                // Only paint chunks for non-huge viewports on valid zooms (keeps CI fast while
                // still verifying degenerate viewports & zooms never panic/OOM).
                if vw <= 1440.0 && vh <= 900.0 && (!zoom.is_finite() || zoom <= 0.0 || zoom >= 0.42)
                {
                    let painted = chunks.visible(&cam, vw, vh);
                    for (i, p) in painted.iter().enumerate() {
                        assert!(
                            p.rect.iter().all(|v| v.is_finite()),
                            "{ctx}: non-finite chunk[{i}].rect = {:?}",
                            p.rect
                        );
                    }
                }
            }
        }

        // Render chunks & pieces directly centered on a visible city of every era (1..=9) so
        // every era's city art and banners are exercised and verified finite.
        if name == "dense" {
            for era in 1u8..=9 {
                let city = view
                    .cities
                    .iter()
                    .find(|c| {
                        c.visible && view.players.iter().any(|p| p.id == c.owner && p.era == era)
                    })
                    .unwrap_or_else(|| panic!("missing visible city for era {era}"));
                let pos = geom::hex_center(city.pos);
                for zoom in [0.9_f32, 2.4_f32] {
                    let cam = Camera { center: pos, zoom };
                    let ctx = format!("era {era} city '{}' zoom={zoom}", city.name);
                    let painted = chunks.visible(&cam, 1000.0, 600.0);
                    assert!(
                        !painted.is_empty(),
                        "{ctx}: expected painted terrain chunks"
                    );
                    for (i, p) in painted.iter().enumerate() {
                        assert!(
                            p.rect.iter().all(|v| v.is_finite()),
                            "{ctx}: non-finite chunk[{i}].rect = {:?}",
                            p.rect
                        );
                    }
                    let (q, t) = pieces.visible_layers(&cam, 1000.0, 600.0);
                    assert!(!q.is_empty(), "{ctx}: expected rendered city piece quads");
                    assert_finite_quads(&q, &ctx);
                    assert_finite_quads(&t, &format!("{ctx} tags"));
                }
            }
        }

        // Combat playback timestamps on dense view.
        if name == "dense"
            && let Some(plan) = &plan
        {
            for t in [0.0f64, 250.0, 600.0, 1200.0, 2500.0] {
                pieces.set_fx(Some(PieceFx::at(plan, t)));
                let cam = Camera {
                    center: city_center,
                    zoom: 2.4,
                };
                let (quads, tags) = pieces.visible_layers(&cam, 1440.0, 900.0);
                assert_finite_quads(&quads, &format!("combat pieces t={t}"));
                assert_finite_quads(&tags, &format!("combat tags t={t}"));

                let delay = |hex: Hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
                let mut cues = cues_at(
                    &raw_cues,
                    t,
                    false,
                    Some(&delay),
                    Some(&|h| plan.cue_leave(h)),
                );
                pieces.place_cues(&mut cues, &cam, 1440.0, 900.0);

                let fx1 = effects.frame(Some((plan, t)), &cues, &seats, &cam, 1440.0, 900.0);
                let fx2 = effects.frame(Some((plan, t)), &cues, &seats, &cam, 1440.0, 900.0);
                assert_finite_fx(&fx1, &format!("combat fx t={t}"));
                assert_eq!(
                    hash_fx(&fx1),
                    hash_fx(&fx2),
                    "Effects::frame non-deterministic at t={t}"
                );
            }
            pieces.set_fx(None);
        }
    }

    // Determinism check: two independent Pieces instances produce identical hashes.
    let cam_strat = Camera {
        center: city_center,
        zoom: 0.9, // 0.45 CSS at dpr 2 -> strategy/far zoom
    };
    let cam_tact = Camera {
        center: city_center,
        zoom: 2.4, // 1.2 CSS at dpr 2 -> tactical/near zoom
    };
    for (label, cam) in [("strategy", cam_strat), ("tactical", cam_tact)] {
        let mut p1 = Pieces::new(art.clone(), 2.0, false);
        let mut p2 = Pieces::new(art.clone(), 2.0, false);
        p1.update(&dense);
        p2.update(&dense);
        p1.set_focus(focus.clone());
        p2.set_focus(focus.clone());
        let (q1, t1) = p1.visible_layers(&cam, 1440.0, 900.0);
        let (q2, t2) = p2.visible_layers(&cam, 1440.0, 900.0);
        assert_eq!(hash_quads(&q1), hash_quads(&q2), "{label} pieces quads");
        assert_eq!(hash_quads(&t1), hash_quads(&t2), "{label} pieces tags");
    }
}

#[test]
fn rapid_turn_transitions_and_chunk_determinism() {
    let art = common::art();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let text = std::fs::read_to_string(path).unwrap();
    let wrapper: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut game = legatum_wasm::Game::from_save_json(wrapper["game"].as_str().unwrap()).unwrap();
    let me = game.first_human().unwrap_or(0);

    let v0 = Arc::new(game.player_view(me).unwrap());
    let anchor = v0
        .cities
        .iter()
        .find(|c| c.owner == v0.me)
        .map(|c| c.pos)
        .unwrap();
    let (ac, ar) = anchor.to_offset();
    let cam_tact = Camera::on_tile(ac, ar, 1.2);
    let cam_strat = Camera::on_tile(ac, ar, 0.45);

    let mut chunks = Chunks::new(&v0, art.clone(), 1.0, false);
    let mut pieces = Pieces::new(art.clone(), 1.0, false);
    pieces.update_shared(v0.clone());
    let mut overlay = Overlay::new(Some(art.clone()), 1.0);

    for turn in 0..4 {
        game.end_turn_json("").unwrap();
        let view = Arc::new(game.player_view(me).unwrap());
        chunks.update_shared(view.clone());
        pieces.update_shared(view.clone());
        overlay.set(Marks {
            camps: camp_marks(&view),
            selected: view.cities.first().map(|c| c.pos),
            yields: yield_tiles(&view),
            ..Marks::default()
        });

        for (label, cam) in [("tactical", cam_tact), ("strategy", cam_strat)] {
            let painted = chunks.visible(&cam, 1000.0, 600.0);
            for p in &painted {
                assert!(p.rect.iter().all(|v| v.is_finite()));
            }
            let (q, t) = pieces.visible_layers(&cam, 1000.0, 600.0);
            assert_finite_quads(&q, &format!("turn {turn} {label} pieces"));
            assert_finite_quads(&t, &format!("turn {turn} {label} tags"));

            let (om, oq) = overlay.build(cam.zoom);
            assert_finite_mesh(&om, &format!("turn {turn} {label} overlay"));
            assert_finite_quads(&oq, &format!("turn {turn} {label} overlay quads"));
        }

        let mm = Minimap::new(view.clone(), 220.0, 140.0, 1.0).expect("minimap");
        let pm = mm.draw(&MiniMarks::default());
        assert!(pm.width() > 0 && pm.height() > 0);
    }

    // Verify final updated chunks match a freshly constructed Chunks byte-for-byte.
    let final_view = Arc::new(game.player_view(me).unwrap());
    let mut fresh = Chunks::new(&final_view, art, 1.0, false);
    let got = chunks.visible(&cam_tact, 1000.0, 600.0);
    let want = fresh.visible(&cam_tact, 1000.0, 600.0);
    assert_eq!(got.len(), want.len());
    for (a, b) in got.iter().zip(&want) {
        assert_eq!(a.rect, b.rect);
        assert_eq!(hash_pixmap(&a.pixels), hash_pixmap(&b.pixels));
    }
}

/// Regression (Blocker 1): wide campaign arrows at max supported zoom (4.78 dev / 2.39 CSS at
/// DPR 2) must paint completely in BOTH directions without clipping either endpoint.
#[test]
fn campaign_arrow_unclipped_both_directions_at_max_zoom() {
    let dpr = 2.0_f64;
    let zoom = 4.78_f32;
    let css = zoom as f64 / dpr;
    let left_hex = Hex::from_offset(2, 2);
    let right_hex = Hex::from_offset(30, 2);
    let left_world = geom::hex_center(left_hex);
    let right_world = geom::hex_center(right_hex);

    let has_opaque_in_col = |pm: &tiny_skia::Pixmap, x: u32| -> bool {
        let w = pm.width() as usize;
        let x = x as usize;
        (0..pm.height() as usize).any(|y| pm.data()[4 * (y * w + x) + 3] != 0)
    };

    for (name, from, to, expect_x0, expect_x1) in [
        (
            "forward (2,2)->(30,2)",
            left_hex,
            right_hex,
            left_world[0] + 0.45 * geom::HEX_SIZE,
            right_world[0] - 0.7 * geom::HEX_SIZE + (3.0 / css) as f32,
        ),
        (
            "reverse (30,2)->(2,2)",
            right_hex,
            left_hex,
            left_world[0] + 0.7 * geom::HEX_SIZE - (3.0 / css) as f32,
            right_world[0] - 0.45 * geom::HEX_SIZE,
        ),
    ] {
        let mut ov = Overlay::new(None, dpr);
        ov.set(Marks {
            campaign_arrows: vec![CampaignArrow {
                from: vec![from],
                to,
                label: "March".into(),
                tag: "Marching".into(),
            }],
            ..Marks::default()
        });
        let (_m, quads) = ov.build(zoom);
        assert_eq!(quads.len(), 1, "{name}: expected 1 campaign arrow quad");
        let q = &quads[0];
        let (pw, ph) = (q.pixels.width(), q.pixels.height());
        assert_eq!(
            (pw, ph),
            (8157, 151),
            "{name}: unexpected finished sprite dimensions"
        );
        assert!(
            (q.rect[0] - expect_x0).abs() < 1.5,
            "{name}: left world bound {} missed expected {expect_x0}",
            q.rect[0]
        );
        assert!(
            (q.rect[2] - expect_x1).abs() < 1.5,
            "{name}: right world bound {} missed expected {expect_x1}",
            q.rect[2]
        );
        // Pen::finish keeps 1px transparent padding on each side, so non-zero pixels sit at x=1 and x=pw-2.
        assert!(
            has_opaque_in_col(&q.pixels, 1),
            "{name}: missing painted pixels at left end"
        );
        assert!(
            has_opaque_in_col(&q.pixels, pw - 2),
            "{name}: missing painted pixels at right end"
        );
    }
}

/// Regression (Review 8090230322, Finding 1): oversized campaign arrows whose padded canvas exceeds
/// `Pen`'s area or side limit (including when only padding pushes it over the limit) must paint in
/// bounded sections without clipping either endpoint in either direction.
#[test]
fn campaign_arrow_oversized_tiled_matches_endpoints_all_reproducers() {
    let dpr = 2.0_f64;

    let has_opaque_in_col = |pm: &tiny_skia::Pixmap, x: u32| -> bool {
        let w = pm.width() as usize;
        let x = x as usize;
        (0..pm.height() as usize).any(|y| pm.data()[4 * (y * w + x) + 3] != 0)
    };
    let has_opaque_in_row = |pm: &tiny_skia::Pixmap, y: u32| -> bool {
        let w = pm.width() as usize;
        let row = &pm.data()[4 * y as usize * w..4 * (y as usize + 1) * w];
        row.as_chunks::<4>().0.iter().any(|p| p[3] != 0)
    };

    // All three reproducers from review 8090230322, checked in BOTH forward and reverse directions:
    // 1. Padding-only area overflow: (2,1) -> (33,37) at zoom 4.25 (master 8121x8167, end (2072.36, 1981.53))
    // 2. Area overflow: (1,1) -> (46,30) at zoom 4.78 (master 13116x7438, end x=2847.71)
    // 3. Side-limit overflow: (2,2) -> (58,2) at zoom 4.8 (master 16571x152)
    struct Case {
        name: &'static str,
        from: (i32, i32),
        to: (i32, i32),
        zoom: f32,
        expect_size: (u32, u32),
        expect_max_x: Option<f32>,
        expect_max_y: Option<f32>,
    }

    let cases = [
        Case {
            name: "padding-only overflow forward (2,1)->(33,37) @ 4.25",
            from: (2, 1),
            to: (33, 37),
            zoom: 4.25,
            expect_size: (8121, 8167),
            expect_max_x: Some(2072.36),
            expect_max_y: Some(1981.53),
        },
        Case {
            name: "padding-only overflow reverse (33,37)->(2,1) @ 4.25",
            from: (33, 37),
            to: (2, 1),
            zoom: 4.25,
            expect_size: (8121, 8167),
            expect_max_x: None,
            expect_max_y: None,
        },
        Case {
            name: "area overflow forward (1,1)->(46,30) @ 4.78",
            from: (1, 1),
            to: (46, 30),
            zoom: 4.78,
            expect_size: (13116, 7438),
            expect_max_x: Some(2847.71),
            expect_max_y: None,
        },
        Case {
            name: "area overflow reverse (46,30)->(1,1) @ 4.78",
            from: (46, 30),
            to: (1, 1),
            zoom: 4.78,
            expect_size: (13116, 7438),
            expect_max_x: None,
            expect_max_y: None,
        },
        Case {
            name: "side limit overflow forward (2,2)->(58,2) @ 4.8",
            from: (2, 2),
            to: (58, 2),
            zoom: 4.8,
            expect_size: (16571, 152),
            expect_max_x: None,
            expect_max_y: None,
        },
        Case {
            name: "side limit overflow reverse (58,2)->(2,2) @ 4.8",
            from: (58, 2),
            to: (2, 2),
            zoom: 4.8,
            expect_size: (16571, 152),
            expect_max_x: None,
            expect_max_y: None,
        },
    ];

    for c in &cases {
        let from_hex = Hex::from_offset(c.from.0, c.from.1);
        let to_hex = Hex::from_offset(c.to.0, c.to.1);
        let arrow = CampaignArrow {
            from: vec![from_hex],
            to: to_hex,
            label: "March".into(),
            tag: "Marching".into(),
        };
        let mut ov = Overlay::new(None, dpr);
        ov.set(Marks {
            campaign_arrows: vec![arrow.clone()],
            ..Marks::default()
        });
        let (_m, quads) = ov.build(c.zoom);
        assert!(
            quads.len() > 1,
            "{}: expected bounded tiled quads, got {}",
            c.name,
            quads.len()
        );
        assert_finite_quads(&quads, c.name);

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut left_idx = 0usize;
        let mut right_idx = 0usize;
        let mut top_idx = 0usize;
        let mut bottom_idx = 0usize;

        for (i, q) in quads.iter().enumerate() {
            // Every emitted tile must stay strictly bounded well within GPU/Pen limits.
            assert!(
                q.pixels.width() <= 2050 && q.pixels.height() <= 2050,
                "{}: tile[{i}] exceeded bounded tile size ({}x{})",
                c.name,
                q.pixels.width(),
                q.pixels.height()
            );
            if q.rect[0] < min_x {
                min_x = q.rect[0];
                left_idx = i;
            }
            if q.rect[1] < min_y {
                min_y = q.rect[1];
                top_idx = i;
            }
            if q.rect[2] > max_x {
                max_x = q.rect[2];
                right_idx = i;
            }
            if q.rect[3] > max_y {
                max_y = q.rect[3];
                bottom_idx = i;
            }
        }

        // Verify every tile has properly inset 1 px gutter UVs and no two tile quads overlap.
        let px_world = 1.0 / c.zoom;
        for (i, q) in quads.iter().enumerate() {
            let (tw, th) = (q.pixels.width() as f32, q.pixels.height() as f32);
            let expect_uv = [1.0 / tw, 1.0 / th, (tw - 1.0) / tw, (th - 1.0) / th];
            assert_eq!(
                q.uv, expect_uv,
                "{}: tile[{i}] UV not inset by 1 px",
                c.name
            );
        }
        for i in 0..quads.len() {
            let a = quads[i].rect;
            for (j, qb) in quads.iter().enumerate().skip(i + 1) {
                let b = qb.rect;
                let overlap_x = a[0] < b[2] - 0.01 * px_world && a[2] > b[0] + 0.01 * px_world;
                let overlap_y = a[1] < b[3] - 0.01 * px_world && a[3] > b[1] + 0.01 * px_world;
                assert!(
                    !(overlap_x && overlap_y),
                    "{}: tile[{i}] rect {a:?} overlaps tile[{j}] rect {b:?}",
                    c.name
                );
            }
        }

        // Check exact stitched dimensions against unclipped origin/master sprite dimensions.
        let stitched_w = ((max_x - min_x) * c.zoom).round() as u32;
        let stitched_h = ((max_y - min_y) * c.zoom).round() as u32;
        assert!(
            stitched_w.abs_diff(c.expect_size.0) <= 1 && stitched_h.abs_diff(c.expect_size.1) <= 1,
            "{}: stitched size {stitched_w}x{stitched_h} missed expected {}x{}",
            c.name,
            c.expect_size.0,
            c.expect_size.1
        );

        // Verify both endpoints are covered in world space (army start a and city tip b).
        let army = geom::hex_center(from_hex);
        let city = geom::hex_center(to_hex);
        let dx = (city[0] - army[0]) as f64;
        let dy = (city[1] - army[1]) as f64;
        let len = dx.hypot(dy);
        let (ux, uy) = (dx / len, dy / len);
        let start_pt = [
            army[0] + (ux * geom::HEX_SIZE as f64 * 0.45) as f32,
            army[1] + (uy * geom::HEX_SIZE as f64 * 0.45) as f32,
        ];
        let tip_pt = [
            city[0] - (ux * geom::HEX_SIZE as f64 * 0.7) as f32,
            city[1] - (uy * geom::HEX_SIZE as f64 * 0.7) as f32,
        ];
        for (label, pt) in [("start", start_pt), ("tip", tip_pt)] {
            assert!(
                pt[0] >= min_x && pt[0] <= max_x && pt[1] >= min_y && pt[1] <= max_y,
                "{}: {label} endpoint {pt:?} fell outside stitched bounds [{min_x}, {min_y}, {max_x}, {max_y}]",
                c.name
            );
        }
        if let Some(ex) = c.expect_max_x {
            assert!(
                (max_x - ex).abs() < 0.25,
                "{}: max_x {max_x:.2} missed expected {ex:.2}",
                c.name
            );
        }
        if let Some(ey) = c.expect_max_y {
            assert!(
                (max_y - ey).abs() < 0.25,
                "{}: max_y {max_y:.2} missed expected {ey:.2}",
                c.name
            );
        }

        // Verify clear 1 px outer rim and actual non-zero painted pixels at all four outer edges
        // (with the 1 px outer transparent rim + 1 px gutter, painted pixels begin at col 1 or 2).
        assert!(
            !has_opaque_in_col(&quads[left_idx].pixels, 0),
            "{}: leftmost outer rim not clear",
            c.name
        );
        assert!(
            has_opaque_in_col(&quads[left_idx].pixels, 1)
                || has_opaque_in_col(&quads[left_idx].pixels, 2),
            "{}: missing painted pixels at leftmost edge",
            c.name
        );
        let rw = quads[right_idx].pixels.width();
        assert!(
            !has_opaque_in_col(&quads[right_idx].pixels, rw - 1),
            "{}: rightmost outer rim not clear",
            c.name
        );
        assert!(
            has_opaque_in_col(&quads[right_idx].pixels, rw - 2)
                || has_opaque_in_col(&quads[right_idx].pixels, rw - 3),
            "{}: missing painted pixels at rightmost edge",
            c.name
        );
        assert!(
            !has_opaque_in_row(&quads[top_idx].pixels, 0),
            "{}: topmost outer rim not clear",
            c.name
        );
        assert!(
            has_opaque_in_row(&quads[top_idx].pixels, 1)
                || has_opaque_in_row(&quads[top_idx].pixels, 2),
            "{}: missing painted pixels at topmost edge",
            c.name
        );
        let bh = quads[bottom_idx].pixels.height();
        assert!(
            !has_opaque_in_row(&quads[bottom_idx].pixels, bh - 1),
            "{}: bottommost outer rim not clear",
            c.name
        );
        assert!(
            has_opaque_in_row(&quads[bottom_idx].pixels, bh - 2)
                || has_opaque_in_row(&quads[bottom_idx].pixels, bh - 3),
            "{}: missing painted pixels at bottommost edge",
            c.name
        );

        // Hover-only mark update reuses every cached tile pixmap; clearing evicts every tile.
        ov.set(Marks {
            campaign_arrows: vec![arrow],
            hover: Some(HoverMark {
                hex: Hex::from_offset(5, 5),
                select: None,
            }),
            ..Marks::default()
        });
        let (_m2, quads2) = ov.build(c.zoom);
        assert_eq!(quads.len(), quads2.len());
        for (a, b) in quads.iter().zip(&quads2) {
            assert!(
                Arc::ptr_eq(&a.pixels, &b.pixels),
                "{}: hover update should reuse cached tiled arrow pixmap",
                c.name
            );
        }
        let weaks: Vec<_> = quads.iter().map(|q| Arc::downgrade(&q.pixels)).collect();
        drop(quads);
        drop(quads2);
        ov.set(Marks::default());
        let (_m3, quads3) = ov.build(c.zoom);
        assert!(quads3.is_empty());
        for (i, w) in weaks.iter().enumerate() {
            assert!(
                w.upgrade().is_none(),
                "{}: tile[{i}] leaked after clearing marks",
                c.name
            );
        }
    }
}

/// Software equivalent of `gpu.rs` (`FilterMode::Linear`, `AddressMode::Repeat`,
/// `PREMULTIPLIED_ALPHA_BLENDING`, top-left fill convention) for compositing `SpriteQuad`s over a
/// sub-window `[wx0, wy0, wx1, wy1]` of a `(w, h)` viewport.
fn composite_quads_window(
    quads: &[SpriteQuad],
    camera: &Camera,
    viewport: (u32, u32),
    win: [u32; 4],
) -> Vec<[u8; 4]> {
    let (w, h) = viewport;
    let [wx0, wy0, wx1, wy1] = win;
    let bg = legatum_render::palette::BACKGROUND;
    let mut out = Vec::with_capacity(((wx1 - wx0) * (wy1 - wy0)) as usize);
    for sy in wy0..wy1 {
        for sx in wx0..wx1 {
            let mut dst = [
                bg[0] as f64 / 255.0,
                bg[1] as f64 / 255.0,
                bg[2] as f64 / 255.0,
                1.0,
            ];
            let world =
                camera.screen_to_world(sx as f32 + 0.5, sy as f32 + 0.5, w as f32, h as f32);
            for q in quads {
                if world[0] < q.rect[0]
                    || world[0] >= q.rect[2]
                    || world[1] < q.rect[1]
                    || world[1] >= q.rect[3]
                {
                    continue;
                }
                let fx = (world[0] - q.rect[0]) as f64 / (q.rect[2] - q.rect[0]) as f64;
                let fy = (world[1] - q.rect[1]) as f64 / (q.rect[3] - q.rect[1]) as f64;
                let u = q.uv[0] as f64 + fx * (q.uv[2] - q.uv[0]) as f64;
                let v = q.uv[1] as f64 + fy * (q.uv[3] - q.uv[1]) as f64;
                let pw = q.pixels.width() as i64;
                let ph = q.pixels.height() as i64;
                let tx = u * pw as f64 - 0.5;
                let ty = v * ph as f64 - 0.5;
                let x0 = tx.floor() as i64;
                let y0 = ty.floor() as i64;
                let ax = tx - x0 as f64;
                let ay = ty - y0 as f64;
                let sample = |ix: i64, iy: i64| -> [f64; 4] {
                    let cx = ix.rem_euclid(pw) as usize;
                    let cy = iy.rem_euclid(ph) as usize;
                    let i = 4 * (cy * pw as usize + cx);
                    let d = q.pixels.data();
                    [
                        d[i] as f64 / 255.0,
                        d[i + 1] as f64 / 255.0,
                        d[i + 2] as f64 / 255.0,
                        d[i + 3] as f64 / 255.0,
                    ]
                };
                let p00 = sample(x0, y0);
                let p10 = sample(x0 + 1, y0);
                let p01 = sample(x0, y0 + 1);
                let p11 = sample(x0 + 1, y0 + 1);
                let alpha = q.alpha.clamp(0.0, 1.0) as f64;
                let mut src = [0.0f64; 4];
                for c in 0..4 {
                    let top = p00[c] * (1.0 - ax) + p10[c] * ax;
                    let bot = p01[c] * (1.0 - ax) + p11[c] * ax;
                    src[c] = (top * (1.0 - ay) + bot * ay) * alpha;
                }
                let inv = 1.0 - src[3];
                for c in 0..4 {
                    dst[c] = (src[c] + dst[c] * inv).clamp(0.0, 1.0);
                }
            }
            out.push([
                (dst[0] * 255.0).round() as u8,
                (dst[1] * 255.0).round() as u8,
                (dst[2] * 255.0).round() as u8,
                (dst[3] * 255.0).round() as u8,
            ]);
        }
    }
    out
}

/// Stitch the owned non-overlapping interiors (`[1..w-1) x [1..h-1)`) of tiled `SpriteQuad`s
/// covering a `crop_px x crop_px` device-pixel window around `center` into a single seamless
/// reference `SpriteQuad` (with `uv = [0, 0, 1, 1]`), snapped to the exact tile pixel grid so
/// bilinear texel centers align identically with the tiles.
fn stitch_reference_crop(
    quads: &[SpriteQuad],
    center: [f32; 2],
    zoom: f32,
    crop_px: u32,
) -> SpriteQuad {
    let anchor = quads
        .iter()
        .find(|q| {
            center[0] >= q.rect[0] - 64.0 / zoom
                && center[0] <= q.rect[2] + 64.0 / zoom
                && center[1] >= q.rect[1] - 64.0 / zoom
                && center[1] <= q.rect[3] + 64.0 / zoom
        })
        .unwrap_or(&quads[0]);
    let half = (crop_px / 2) as f32 / zoom;
    let snap = |origin: f32, target: f32| -> f32 {
        let idx = ((target - origin) * zoom).floor();
        origin + idx / zoom
    };
    let rx0 = snap(anchor.rect[0], center[0] - half);
    let ry0 = snap(anchor.rect[1], center[1] - half);
    let mut pm = tiny_skia::Pixmap::new(crop_px, crop_px).expect("crop pixmap");
    let data = pm.data_mut();
    let cw = crop_px as usize;
    for q in quads {
        let inner_w = (q.pixels.width() - 2) as usize;
        let inner_h = (q.pixels.height() - 2) as usize;
        let qdata = q.pixels.data();
        let qw = q.pixels.width() as usize;
        for py in 0..crop_px as usize {
            let wy = ry0 + (py as f32 + 0.5) / zoom;
            if wy < q.rect[1] || wy >= q.rect[3] {
                continue;
            }
            let ty = (((wy - q.rect[1]) / (q.rect[3] - q.rect[1])) * inner_h as f32)
                .floor()
                .clamp(0.0, (inner_h - 1) as f32) as usize
                + 1;
            for px in 0..crop_px as usize {
                let wx = rx0 + (px as f32 + 0.5) / zoom;
                if wx < q.rect[0] || wx >= q.rect[2] {
                    continue;
                }
                let tx = (((wx - q.rect[0]) / (q.rect[2] - q.rect[0])) * inner_w as f32)
                    .floor()
                    .clamp(0.0, (inner_w - 1) as f32) as usize
                    + 1;
                let si = 4 * (ty * qw + tx);
                let di = 4 * (py * cw + px);
                data[di..di + 4].copy_from_slice(&qdata[si..si + 4]);
            }
        }
    }
    let world_span = crop_px as f32 / zoom;
    SpriteQuad {
        pixels: Arc::new(pm),
        rect: [rx0, ry0, rx0 + world_span, ry0 + world_span],
        uv: [0.0, 0.0, 1.0, 1.0],
        alpha: 1.0,
        turn: None,
    }
}

/// Regression (Review 8091440039, Blocker 1): fractional pans across internal tile joins of a
/// tiled campaign arrow must produce zero 1-pixel transparency seam after linear filtering and
/// premultiplied source-over compositing, both in software filtering and on the real wgpu
/// `Headless` renderer when an adapter is available.
#[test]
fn campaign_arrow_tiled_fractional_pan_has_no_seam() {
    let astra_cam = Camera {
        center: [1106.3551, 1025.0588],
        zoom: 4.25,
    };
    let (vw, vh) = (1000u32, 600u32);
    let art = common::art();
    let mut gpu = Headless::new();

    for (label, use_art, from, to, fixed_cam) in [
        ("no-fonts forward", false, (2, 1), (33, 37), Some(astra_cam)),
        ("no-fonts reverse", false, (33, 37), (2, 1), None),
        (
            "with-fonts forward",
            true,
            (2, 1),
            (33, 37),
            Some(astra_cam),
        ),
    ] {
        let mut ov = Overlay::new(use_art.then(|| art.clone()), 2.0);
        ov.set(Marks {
            campaign_arrows: vec![CampaignArrow {
                from: vec![Hex::from_offset(from.0, from.1)],
                to: Hex::from_offset(to.0, to.1),
                label: "March".into(),
                tag: "Marching".into(),
            }],
            ..Marks::default()
        });
        let (_mesh, quads) = ov.build(astra_cam.zoom);
        assert!(quads.len() > 1, "{label}: expected tiled campaign arrow");
        assert_finite_quads(&quads, label);

        // For reverse (which bends to the opposite side of the chord), locate an internal vertical
        // tile join where the solid hatched band crosses the seam and center half a pixel off it.
        let cam = fixed_cam.unwrap_or_else(|| {
            let z = astra_cam.zoom;
            let (seam_x, seam_y) = quads
                .iter()
                .find_map(|a| {
                    quads.iter().find_map(|b| {
                        if (a.rect[2] - b.rect[0]).abs() > 1e-4 {
                            return None;
                        }
                        let y_lo = a.rect[1].max(b.rect[1]);
                        let y_hi = a.rect[3].min(b.rect[3]);
                        if y_hi - y_lo < 40.0 / z {
                            return None;
                        }
                        // Scan along the right interior column of `a` for solid hatched ink.
                        let aw = a.pixels.width() as usize;
                        let ah = a.pixels.height() as usize;
                        let inner_h = ah - 2;
                        let data = a.pixels.data();
                        for row in 1..=inner_h {
                            let idx = 4 * (row * aw + (aw - 2));
                            if data[idx + 3] == 253 && data[idx] > 100 && data[idx + 1] < 80 {
                                let wy = a.rect[1] + (row as f32 - 0.5) / z;
                                if wy > y_lo + 10.0 / z && wy < y_hi - 10.0 / z {
                                    return Some((a.rect[2], wy));
                                }
                            }
                        }
                        None
                    })
                })
                .expect("expected internal vertical seam crossing reverse arrow band");
            Camera {
                center: [seam_x + 0.5 / z, seam_y + 0.35 / z],
                zoom: z,
            }
        });

        // Build a pixel-grid-aligned single-canvas reference crop centered on the seam.
        let ref_quad = stitch_reference_crop(&quads, cam.center, cam.zoom, 128);

        // 1. Exact GPU-equivalent bilinear UV sampling + premultiplied source-over across the
        //    64x64 center window (screen x=468..532, y=268..332, containing seam col x=500).
        let win = [468u32, 268u32, 532u32, 332u32];
        let [wx0, wy0, wx1, wy1] = win;
        let tiled_sw = composite_quads_window(&quads, &cam, (vw, vh), win);
        let ref_sw = composite_quads_window(std::slice::from_ref(&ref_quad), &cam, (vw, vh), win);

        let mut max_diff_sw = 0u8;
        let mut worst_sw = (0u32, 0u32, [0u8; 4], [0u8; 4]);
        for sy in wy0..wy1 {
            for sx in wx0..wx1 {
                let idx = ((sy - wy0) * (wx1 - wx0) + (sx - wx0)) as usize;
                let a = tiled_sw[idx];
                let b = ref_sw[idx];
                let d = (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
                if d > max_diff_sw {
                    max_diff_sw = d;
                    worst_sw = (sx, sy, a, b);
                }
            }
        }
        assert!(
            max_diff_sw <= 2,
            "{label} (software bilinear): seam diff {max_diff_sw} at ({},{}) tiled={:?} ref={:?}",
            worst_sw.0,
            worst_sw.1,
            worst_sw.2,
            worst_sw.3
        );
        // Verify pixel (500, 300) is solid dark ink/hatch (no background bleed from a seam).
        let center_idx = ((300 - wy0) * (wx1 - wx0) + (500 - wx0)) as usize;
        let p500 = tiled_sw[center_idx];
        assert!(
            p500[3] == 255 && p500[1] < 85 && p500[2] < 65,
            "{label}: pixel (500,300) looks seam-blended: {p500:?}"
        );

        // 2. End-to-end wgpu `Headless` render check (linear sampler + 4x MSAA + premultiplied
        //    blend) whenever a GPU/software adapter is available.
        if let Some(gpu) = gpu.as_mut() {
            let empty = Mesh::default();
            gpu.set_overlay(&empty, &quads);
            let tiled_gpu = gpu.render(&empty, &cam, vw, vh);
            gpu.set_overlay(&empty, &[ref_quad]);
            let ref_gpu = gpu.render(&empty, &cam, vw, vh);

            let mut max_diff_gpu = 0u8;
            let mut worst_gpu = (0u32, 0u32, [0u8; 4], [0u8; 4]);
            for sy in wy0..wy1 {
                for sx in wx0..wx1 {
                    let i = 4 * (sy as usize * vw as usize + sx as usize);
                    let a = [
                        tiled_gpu[i],
                        tiled_gpu[i + 1],
                        tiled_gpu[i + 2],
                        tiled_gpu[i + 3],
                    ];
                    let b = [ref_gpu[i], ref_gpu[i + 1], ref_gpu[i + 2], ref_gpu[i + 3]];
                    let d = (0..4).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0);
                    if d > max_diff_gpu {
                        max_diff_gpu = d;
                        worst_gpu = (sx, sy, a, b);
                    }
                }
            }
            assert!(
                max_diff_gpu <= 2,
                "{label} (wgpu Headless): seam diff {max_diff_gpu} at ({},{}) tiled={:?} ref={:?}",
                worst_gpu.0,
                worst_gpu.1,
                worst_gpu.2,
                worst_gpu.3
            );
        }
    }
}

/// Regression (Review 8091440039, Blocker 2): campaign arrows whose virtual canvas exceeds
/// `MAX_CAMPAIGN_SPAN` (65,536 px) or the output pixel budget (such as high-DPR displays at
/// DPR 8 / CSS zoom 2.4 -> device zoom 19.2, or extreme stress zoom 200.0) must downscale
/// rasterization uniformly and keep the full uncropped world path from army to city in both
/// directions within strictly bounded output memory.
#[test]
fn campaign_arrow_span_limit_transition_never_truncates() {
    const MAX_OUTPUT_BYTES: usize = 64 * 1024 * 1024 * 4;

    struct Case {
        name: &'static str,
        dpr: f64,
        zoom: f32,
        from: (i32, i32),
        to: (i32, i32),
        expect_max_x: Option<f32>,
    }

    let cases = [
        // Just below 65,536 px span (62,134 px at DPR 7.5, CSS 2.4 -> device 18.0).
        Case {
            name: "below span limit forward (2,2)->(58,2) @ dpr=7.5 zoom=18.0",
            dpr: 7.5,
            zoom: 18.0,
            from: (2, 2),
            to: (58, 2),
            expect_max_x: Some(3592.62),
        },
        // Exact Review 8091440039 Blocker 2 reproducer: DPR 8, CSS 2.4 -> device 19.2 (~66,276 px).
        Case {
            name: "above span limit forward (2,2)->(58,2) @ dpr=8 zoom=19.2",
            dpr: 8.0,
            zoom: 19.2,
            from: (2, 2),
            to: (58, 2),
            expect_max_x: Some(3592.62),
        },
        Case {
            name: "above span limit reverse (58,2)->(2,2) @ dpr=8 zoom=19.2",
            dpr: 8.0,
            zoom: 19.2,
            from: (58, 2),
            to: (2, 2),
            // Reverse starts at the army hex (58,2) inset 0.45*HEX_SIZE (vs 0.7*HEX_SIZE at city).
            expect_max_x: Some(3600.46),
        },
        // Full Large diagonal at DPR 8, CSS 2.4 -> exercises both span and output-pixel budgets.
        Case {
            name: "high-dpr diagonal forward (1,1)->(58,58) @ dpr=8 zoom=19.2",
            dpr: 8.0,
            zoom: 19.2,
            from: (1, 1),
            to: (58, 58),
            expect_max_x: None,
        },
        Case {
            name: "high-dpr diagonal reverse (58,58)->(1,1) @ dpr=8 zoom=19.2",
            dpr: 8.0,
            zoom: 19.2,
            from: (58, 58),
            to: (1, 1),
            expect_max_x: None,
        },
        // Pathological stress zoom (zoom = 200.0 at DPR 2.0): still uncropped and bounded.
        Case {
            name: "stress zoom forward (2,2)->(58,2) @ dpr=2 zoom=200",
            dpr: 2.0,
            zoom: 200.0,
            from: (2, 2),
            to: (58, 2),
            expect_max_x: None,
        },
        Case {
            name: "stress zoom reverse (58,2)->(2,2) @ dpr=2 zoom=200",
            dpr: 2.0,
            zoom: 200.0,
            from: (58, 2),
            to: (2, 2),
            expect_max_x: None,
        },
    ];

    for c in &cases {
        let from_hex = Hex::from_offset(c.from.0, c.from.1);
        let to_hex = Hex::from_offset(c.to.0, c.to.1);
        let mut ov = Overlay::new(None, c.dpr);
        ov.set(Marks {
            campaign_arrows: vec![CampaignArrow {
                from: vec![from_hex],
                to: to_hex,
                label: "March".into(),
                tag: "Marching".into(),
            }],
            ..Marks::default()
        });
        let (_mesh, quads) = ov.build(c.zoom);
        assert!(!quads.is_empty(), "{}: expected non-empty quads", c.name);
        assert_finite_quads(&quads, c.name);

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut total_bytes = 0usize;
        for (i, q) in quads.iter().enumerate() {
            assert!(
                q.pixels.width() <= 2050 && q.pixels.height() <= 2050,
                "{}: tile[{i}] exceeded bounded tile dim ({}x{})",
                c.name,
                q.pixels.width(),
                q.pixels.height()
            );
            total_bytes += q.pixels.data().len();
            min_x = min_x.min(q.rect[0]);
            min_y = min_y.min(q.rect[1]);
            max_x = max_x.max(q.rect[2]);
            max_y = max_y.max(q.rect[3]);
        }
        assert!(
            total_bytes <= MAX_OUTPUT_BYTES,
            "{}: total output memory {total_bytes} bytes exceeded {MAX_OUTPUT_BYTES} bytes",
            c.name
        );

        // Verify both endpoints (army start `a` and city tip `b`) are covered in world space
        // with actual painted pixels near both ends.
        let army = geom::hex_center(from_hex);
        let city = geom::hex_center(to_hex);
        let dx = (city[0] - army[0]) as f64;
        let dy = (city[1] - army[1]) as f64;
        let len = dx.hypot(dy);
        let (ux, uy) = (dx / len, dy / len);
        let start_pt = [
            army[0] + (ux * geom::HEX_SIZE as f64 * 0.45) as f32,
            army[1] + (uy * geom::HEX_SIZE as f64 * 0.45) as f32,
        ];
        let tip_pt = [
            city[0] - (ux * geom::HEX_SIZE as f64 * 0.7) as f32,
            city[1] - (uy * geom::HEX_SIZE as f64 * 0.7) as f32,
        ];
        for (end_label, pt) in [("start", start_pt), ("tip", tip_pt)] {
            assert!(
                pt[0] >= min_x && pt[0] <= max_x && pt[1] >= min_y && pt[1] <= max_y,
                "{}: {end_label} endpoint {pt:?} fell outside bounds [{min_x:.2}, {min_y:.2}, {max_x:.2}, {max_y:.2}]",
                c.name
            );
            let covering = quads.iter().find(|q| {
                pt[0] >= q.rect[0] && pt[0] <= q.rect[2] && pt[1] >= q.rect[1] && pt[1] <= q.rect[3]
            });
            let q = covering.unwrap_or_else(|| {
                panic!("{}: no tile covers {end_label} endpoint {pt:?}", c.name)
            });
            let has_painted = q.pixels.data().as_chunks::<4>().0.iter().any(|p| p[3] > 0);
            assert!(
                has_painted,
                "{}: tile covering {end_label} endpoint has no painted pixels",
                c.name
            );
        }
        if let Some(ex) = c.expect_max_x {
            assert!(
                (max_x - ex).abs() < 1.0,
                "{}: max_x {max_x:.2} missed expected uncropped {ex:.2}",
                c.name
            );
        }
    }
}

/// Regression (Blocker 2): replacing or clearing campaign arrows must evict unused pixmaps so
/// memory stays bounded to active arrows, while hover-only mark changes still hit the cache.
#[test]
fn campaign_arrow_cache_evicts_removed_and_reuses_on_hover() {
    let mut ov = Overlay::new(None, 2.0);
    let zoom = 2.4_f32;
    let mut weaks = Vec::new();

    for i in 1..=5 {
        ov.set(Marks {
            campaign_arrows: vec![CampaignArrow {
                from: vec![Hex::from_offset(i, 2)],
                to: Hex::from_offset(24, 16),
                label: "March".into(),
                tag: "Marching".into(),
            }],
            ..Marks::default()
        });
        let (_m, quads) = ov.build(zoom);
        assert_eq!(quads.len(), 1);
        weaks.push(Arc::downgrade(&quads[0].pixels));
        drop(quads);
        // Every previously replaced arrow must already be evicted.
        for (j, w) in weaks[..weaks.len() - 1].iter().enumerate() {
            assert!(
                w.upgrade().is_none(),
                "arrow {} leaked after replacement by arrow {i}",
                j + 1
            );
        }
    }

    // Clearing marks and rebuilding must evict the final arrow as well (zero retained bytes).
    ov.set(Marks::default());
    let (_m, quads) = ov.build(zoom);
    assert!(quads.is_empty());
    for (j, w) in weaks.iter().enumerate() {
        assert!(
            w.upgrade().is_none(),
            "arrow {} still retained after clearing marks",
            j + 1
        );
    }

    // Hover-only changes must reuse the cached campaign arrow pixmap without repainting.
    let arrow = CampaignArrow {
        from: vec![Hex::from_offset(2, 2)],
        to: Hex::from_offset(24, 16),
        label: "March".into(),
        tag: "Marching".into(),
    };
    ov.set(Marks {
        campaign_arrows: vec![arrow.clone()],
        hover: None,
        ..Marks::default()
    });
    let (_m1, q1) = ov.build(zoom);
    ov.set(Marks {
        campaign_arrows: vec![arrow],
        hover: Some(HoverMark {
            hex: Hex::from_offset(10, 10),
            select: None,
        }),
        ..Marks::default()
    });
    let (_m2, q2) = ov.build(zoom);
    assert_eq!(q1.len(), 1);
    assert_eq!(q2.len(), 1);
    assert!(
        Arc::ptr_eq(&q1[0].pixels, &q2[0].pixels),
        "hover-only mark update should reuse cached campaign arrow pixmap"
    );
}

/// Regression (Blocker 3): adjacent f32 zooms that previously rounded to the same `(hex_px as f32)`
/// key must never collide in Overlay's cache.
#[test]
fn campaign_arrow_zoom_cache_no_collision_for_adjacent_f32_zooms() {
    let marks = Marks {
        campaign_arrows: vec![CampaignArrow {
            from: vec![Hex::from_offset(2, 2)],
            to: Hex::from_offset(10, 5),
            label: "March".into(),
            tag: "Marching".into(),
        }],
        ..Marks::default()
    };

    let mut warm = Overlay::new(None, 2.0);
    warm.set(marks.clone());
    let _ = warm.build(1.800_001_5_f32);
    let (_wm, wq) = warm.build(1.800_001_6_f32);

    let mut fresh = Overlay::new(None, 2.0);
    fresh.set(marks);
    let (_fm, fq) = fresh.build(1.800_001_6_f32);

    assert_eq!(wq.len(), 1);
    assert_eq!(fq.len(), 1);
    assert_eq!(wq[0].rect, fq[0].rect);
    assert_eq!(
        (wq[0].pixels.width(), wq[0].pixels.height()),
        (fq[0].pixels.width(), fq[0].pixels.height())
    );
    assert_eq!(
        wq[0].pixels.data(),
        fq[0].pixels.data(),
        "warm render at 1.8000016_f32 after 1.8000015_f32 must match fresh render byte-for-byte"
    );
}

/// Regression (Blocker 4): `Chunks::new` / `TerrainPainter::new` must normalize non-finite and
/// non-positive DPR rather than panicking in `hatch_tile` (`terrain/mod.rs`).
#[test]
fn chunks_new_normalizes_non_finite_and_non_positive_dpr() {
    let art = common::art();
    let view = common::view("p892-sea-rect-t141-air");
    let cam = Camera::fit(view.width, view.height, 1000.0, 600.0);

    for dpr in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, 0.0, -2.0] {
        let mut chunks = Chunks::new(&view, art.clone(), dpr, false);
        let painted = chunks.visible(&cam, 1000.0, 600.0);
        assert!(!painted.is_empty(), "dpr={dpr}: expected painted chunks");
        for p in &painted {
            assert!(
                p.rect.iter().all(|v| v.is_finite()),
                "dpr={dpr}: non-finite chunk rect {:?}",
                p.rect
            );
            assert!(p.pixels.width() > 0 && p.pixels.height() > 0);
        }
    }
}

/// Dense late-game CPU microbenchmark + exact output hash check.
/// Run with:
/// `cargo test -p legatum-render --release --test render_invariants_stress benchmark_dense_lategame_hot_paths -- --ignored --nocapture`
#[test]
#[ignore]
fn benchmark_dense_lategame_hot_paths() {
    let art = common::art();
    let dense = Arc::new(dense_lategame_view());
    let marks = full_marks(&dense);
    let focus = Focus::of_marks(&marks);
    let center = geom::hex_center(dense.cities[0].pos);
    let dpr = 2.0;
    let (w, h) = (1440.0f32, 900.0f32);
    let cam_strat = Camera {
        center,
        zoom: 0.9, // 0.45 CSS px/world px (strategy zoom)
    };
    let cam_tact = Camera {
        center,
        zoom: 2.4, // 1.2 CSS px/world px (tactical zoom)
    };

    // 1. Pieces::visible_layers (per-frame pan hot path, warm sprite cache).
    let mut pieces = Pieces::new(art.clone(), dpr, false);
    pieces.update_shared(dense.clone());
    pieces.set_focus(focus);
    let _ = pieces.visible_layers(&cam_strat, w, h);
    let _ = pieces.visible_layers(&cam_tact, w, h);

    let (q_strat, t_strat) = pieces.visible_layers(&cam_strat, w, h);
    let (q_tact, t_tact) = pieces.visible_layers(&cam_tact, w, h);
    let h_pieces_strat = hash_quads(&q_strat) ^ hash_quads(&t_strat).rotate_left(13);
    let h_pieces_tact = hash_quads(&q_tact) ^ hash_quads(&t_tact).rotate_left(13);

    let iters_pieces = 400u32;
    let t0 = Instant::now();
    for i in 0..iters_pieces {
        let c = Camera {
            center: [center[0] + (i % 7) as f32 * 0.5, center[1]],
            ..cam_strat
        };
        let (q, t) = pieces.visible_layers(&c, w, h);
        std::hint::black_box((q.len(), t.len()));
    }
    let ms_pieces_strat = t0.elapsed().as_secs_f64() * 1e3 / iters_pieces as f64;

    let t0 = Instant::now();
    for i in 0..iters_pieces {
        let c = Camera {
            center: [center[0] + (i % 7) as f32 * 0.5, center[1]],
            ..cam_tact
        };
        let (q, t) = pieces.visible_layers(&c, w, h);
        std::hint::black_box((q.len(), t.len()));
    }
    let ms_pieces_tact = t0.elapsed().as_secs_f64() * 1e3 / iters_pieces as f64;

    // 2. Overlay::build (zoom/mark rebuild hot path) + ring_labels (per-frame).
    let mut ov = Overlay::new(Some(art.clone()), dpr);
    ov.set(marks);
    let (om_s, oq_s) = ov.build(cam_strat.zoom);
    let (otm_s, otq_s) = ov.top().unwrap();
    let h_ov_strat = hash_mesh(&om_s)
        ^ hash_quads(&oq_s).rotate_left(7)
        ^ hash_mesh(&otm_s).rotate_left(17)
        ^ hash_quads(&otq_s).rotate_left(29);
    let (om_t, oq_t) = ov.build(cam_tact.zoom);
    let (otm_t, otq_t) = ov.top().unwrap();
    let h_ov_tact = hash_mesh(&om_t)
        ^ hash_quads(&oq_t).rotate_left(7)
        ^ hash_mesh(&otm_t).rotate_left(17)
        ^ hash_quads(&otq_t).rotate_left(29);

    let iters_ov = 40u32;
    let t0 = Instant::now();
    for _ in 0..iters_ov {
        let (m, q) = ov.build(cam_tact.zoom);
        let top = ov.top();
        std::hint::black_box((m.vertices.len(), q.len(), top.is_some()));
    }
    let ms_ov_tact = t0.elapsed().as_secs_f64() * 1e3 / iters_ov as f64;

    let t0 = Instant::now();
    for _ in 0..iters_ov {
        let (m, q) = ov.build(cam_strat.zoom);
        let top = ov.top();
        std::hint::black_box((m.vertices.len(), q.len(), top.is_some()));
    }
    let ms_ov_strat = t0.elapsed().as_secs_f64() * 1e3 / iters_ov as f64;

    // 3. TerrainPainter::paint_chunk (strategy level 2, tactical level 5) + update.
    let painter = TerrainPainter::new(&dense, art.clone(), dpr);
    let b = painter.bounds();
    let mid_x = (b[0] + b[2]) * 0.5;
    let mid_y = (b[1] + b[3]) * 0.5;
    let cell_for = |level: usize| {
        let cw = legatum_render::terrain::chunk_world(level);
        ((mid_x / cw).floor() as i32, (mid_y / cw).floor() as i32)
    };
    let (sx, sy) = cell_for(2);
    let (tx, ty) = cell_for(5);
    let pm_strat = painter.paint_chunk(2, sx, sy);
    let pm_tact = painter.paint_chunk(5, tx, ty);
    let h_chunk_strat = hash_pixmap(&pm_strat);
    let h_chunk_tact = hash_pixmap(&pm_tact);

    let iters_chunk = 8u32;
    let t0 = Instant::now();
    for _ in 0..iters_chunk {
        let pm = painter.paint_chunk(2, sx, sy);
        std::hint::black_box(pm.data()[0]);
    }
    let ms_chunk_strat = t0.elapsed().as_secs_f64() * 1e3 / iters_chunk as f64;

    let t0 = Instant::now();
    for _ in 0..iters_chunk {
        let pm = painter.paint_chunk(5, tx, ty);
        std::hint::black_box(pm.data()[0]);
    }
    let ms_chunk_tact = t0.elapsed().as_secs_f64() * 1e3 / iters_chunk as f64;

    // TerrainPainter::update on a simulated turn with territory + terrain reveal.
    let mut next_view = (*dense).clone();
    for tile in next_view.tiles.iter_mut().take(80) {
        if !tile.explored {
            tile.explored = true;
            tile.visible = true;
            tile.terrain = Some(Terrain::Grassland);
        }
    }
    let iters_update = 4u32;
    let t0 = Instant::now();
    for _ in 0..iters_update {
        let mut p = painter.clone();
        let rects = p.update(&next_view);
        std::hint::black_box(rects.len());
    }
    let ms_terrain_update = t0.elapsed().as_secs_f64() * 1e3 / iters_update as f64;

    // 4. Effects::frame (dense combat playback).
    let raw_events = dense_combat_events(&dense);
    let events = seen_events(&raw_events);
    let plan = build_combat_plan(&events, Some(&dense), &dense, false).expect("combat plan");
    let raw_cues = battle_cues(&events, &dense);
    let delay = |hex: Hex| plan.cue_delay.get(&hex).copied().unwrap_or(0.0);
    let cues = cues_at(
        &raw_cues,
        350.0,
        false,
        Some(&delay),
        Some(&|h| plan.cue_leave(h)),
    );
    let seats = Seats::of(&dense);
    let mut effects = Effects::new(art, dpr);
    let fx_sample = effects.frame(Some((&plan, 350.0)), &cues, &seats, &cam_tact, w, h);
    let h_fx = hash_fx(&fx_sample);
    let iters_fx = 300u32;
    let t0 = Instant::now();
    for _ in 0..iters_fx {
        let f = effects.frame(Some((&plan, 350.0)), &cues, &seats, &cam_tact, w, h);
        std::hint::black_box(f.mesh.vertices.len());
    }
    let ms_fx = t0.elapsed().as_secs_f64() * 1e3 / iters_fx as f64;

    // 5. scene::build (flat mesh).
    let flat = build(&dense);
    let h_scene = hash_mesh(&flat);
    let iters_scene = 200u32;
    let t0 = Instant::now();
    for _ in 0..iters_scene {
        let m = build(&dense);
        std::hint::black_box(m.vertices.len());
    }
    let ms_scene = t0.elapsed().as_secs_f64() * 1e3 / iters_scene as f64;

    // 6. Minimap::draw.
    let mm = Minimap::new(dense.clone(), 220.0, 140.0, 2.0).expect("minimap");
    let mm_marks = MiniMarks {
        alarms: dense
            .cities
            .iter()
            .take(4)
            .enumerate()
            .map(|(i, c)| (c.id, i.is_multiple_of(2)))
            .collect(),
        viewport: Some([center[0], center[1], 1200.0, 800.0]),
    };
    let h_minimap = hash_pixmap(&mm.draw(&mm_marks));
    let iters_mm = 100u32;
    let t0 = Instant::now();
    for _ in 0..iters_mm {
        let pm = mm.draw(&mm_marks);
        std::hint::black_box(pm.data()[0]);
    }
    let ms_minimap = t0.elapsed().as_secs_f64() * 1e3 / iters_mm as f64;

    eprintln!("=== BENCHMARK DENSE LATEGAME (1440x900 @ dpr=2) ===");
    eprintln!(
        "pieces_visible_strategy : {ms_pieces_strat:8.3} ms/frame | hash={h_pieces_strat:016x}"
    );
    eprintln!(
        "pieces_visible_tactical : {ms_pieces_tact:8.3} ms/frame | hash={h_pieces_tact:016x}"
    );
    eprintln!("overlay_build_strategy  : {ms_ov_strat:8.3} ms/build | hash={h_ov_strat:016x}");
    eprintln!("overlay_build_tactical  : {ms_ov_tact:8.3} ms/build | hash={h_ov_tact:016x}");
    eprintln!(
        "terrain_chunk_strategy  : {ms_chunk_strat:8.3} ms/chunk | hash={h_chunk_strat:016x}"
    );
    eprintln!("terrain_chunk_tactical  : {ms_chunk_tact:8.3} ms/chunk | hash={h_chunk_tact:016x}");
    eprintln!("terrain_update          : {ms_terrain_update:8.3} ms/turn  |");
    eprintln!("effects_frame_tactical  : {ms_fx:8.3} ms/frame | hash={h_fx:016x}");
    eprintln!("scene_build_flat        : {ms_scene:8.3} ms/build | hash={h_scene:016x}");
    eprintln!("minimap_draw            : {ms_minimap:8.3} ms/frame | hash={h_minimap:016x}");
}
