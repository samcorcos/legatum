//! The wonders empires build, and the Yam Relay Station. Each is one solid model about the middle of its hex, in a pack of its
//! own, so only those somebody has built are loaded. One that is being built stands as one of two building sites. The hex
//! lies level under it, and a road goes round it by the back.
//!
//! Everyone is told where a finished one stands, also on land he has not explored. There it stands on a plain plot of its
//! own, the same on every hex, which tells nothing of the land under it.
use super::packets::Sight;
use crate::{geom, noise};
use legatum_core::landmarks::is_landmark;
use legatum_core::types::{BuildingKind, PlayerId, Terrain};
use serde::Deserialize;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_3, PI, TAU};

/// Those whose building site is one of steel and concrete. The others share an older one.
const MODERN: [BuildingKind; 4] = [
    BuildingKind::HighlandParkFordPlant,
    BuildingKind::BletchleyPark,
    BuildingKind::KennedySpaceCenter,
    BuildingKind::Fab18,
];

/// Its place among the natural wonders in the ground's list of hexes: `BUILT` in ground.wgsl.
pub const GROUND: u8 = 15;

/// What one on a plain plot has in the place of fires: `PLOT` in models.wgsl. The plot fades into the fog of war, and what
/// is built on it stands whole.
pub const PLOT: u16 = 8;

/// What one with water has there where the seat knows the land: `BASIN` in models.wgsl. Its second row is 1 while the
/// water stirs.
pub const WATER: u16 = 14;

/// Frames a second the water asks of the page's slow clock: the sea's own.
pub const RATE: u8 = 8;

/// Whether that water can be seen to move where a map unit is so many device pixels.
pub fn stirs(pixels: f32) -> bool {
    pixels > 0.6
}

/// One of them, as `[tile, building]`, or `[tile, building, stage]` while it is being built: 1 to 3, as
/// `constructionStage` in the page counts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct Landmark(pub u32, pub BuildingKind, #[serde(default)] pub u8);

impl Landmark {
    /// The folder of its pack. All that are being built share one.
    pub fn pack(&self) -> String {
        match self.2 {
            0 => format!("landmark-{:?}", self.1).to_lowercase(),
            _ => "landmark-site".into(),
        }
    }

    /// Whether it has water that stirs: `WATER` in landmark_water.py. One that is being built has none.
    pub fn wet(&self) -> bool {
        use BuildingKind::*;
        let kinds = [
            MaribDam,
            GrandCanal,
            SuezCanal,
            VenetianArsenal,
            BletchleyPark,
            GreatLibrary,
            KennedySpaceCenter,
        ];
        self.2 == 0 && kinds.contains(&self.1)
    }

    /// Its model there: on land the seat knows, or on a plain plot.
    pub fn model(&self, known: bool) -> String {
        let on = if known { "land" } else { "plot" };
        match (self.2, MODERN.contains(&self.1)) {
            (0, _) => on.into(),
            (stage, true) => format!("modern-{stage}-{on}"),
            (stage, false) => format!("early-{stage}-{on}"),
        }
    }
}

/// Those one seat is told of, in order.
pub fn read(json: &str, sight: &Sight) -> Result<Vec<Landmark>, String> {
    let (seat, rows): (PlayerId, Vec<Landmark>) =
        serde_json::from_str(json).map_err(|e| e.to_string())?;
    if seat != sight.seat {
        return Err("Another seat's rows".into());
    }
    let on = |l: &Landmark| (l.0 as usize) < sight.tiles.len();
    if !rows.iter().all(|l| on(l) && is_landmark(l.1) && l.2 < 4)
        || !rows.windows(2).all(|w| w[0].0 < w[1].0)
    {
        return Err("Wrong rows".into());
    }
    Ok(rows)
}

/// Where a piece stands on one, from its hex's middle, and how high over the ground.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Place(pub [f32; 2], pub f32);

impl Place {
    /// The same standing spot after turning the landmark clockwise by `turn` radians.
    pub fn turned(self, turn: f32) -> Self {
        if turn == 0. {
            return self;
        }
        let (s, c) = turn.sin_cos();
        let [x, y] = self.0;
        Self([c * x - s * y, s * x + c * y], self.1)
    }
}

/// A short water channel joining a water wonder's rim to an adjacent river or Coast/Ocean edge,
/// in local map units from the hex's middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Channel {
    /// Start point tucked under the wonder's rim.
    pub from: [f32; 2],
    /// End point inside the adjacent river or sea.
    pub to: [f32; 2],
    /// Channel half-width in map units (encoded into `Shores` texels).
    pub half_width: f32,
    /// Flow direction (radians clockwise from east) for river streak animation.
    pub flow: f32,
    /// True when joining Coast/Ocean rather than a river.
    pub sea: bool,
}

/// Orientation and connecting water channel(s) for a finished water wonder (`MaribDam` or `GrandCanal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facing {
    /// Clockwise rotation from above (radians), passed to `Stand.turn`.
    pub turn: f32,
    /// One channel for Marib Dam; one or two channels for Grand Canal when water lies on both sides.
    pub channels: [Option<Channel>; 2],
}

/// Whether `kind` is a water wonder whose 3D model turns to meet adjacent water with a short channel.
pub const fn joins_water(kind: BuildingKind) -> bool {
    matches!(kind, BuildingKind::MaribDam | BuildingKind::GrandCanal)
}

fn rotate([x, y]: [f32; 2], a: f32) -> [f32; 2] {
    let (s, c) = a.sin_cos();
    [c * x - s * y, s * x + c * y]
}

fn wrap_pi(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// Model-space mouths of the water wonders (measured from `assets/tabletop/landmark-{maribdam,grandcanal}`):
/// - Marib Dam pours straight south (`+y`, angle `FRAC_PI_2`) through its south basin rim (`y ≈ 22..25`).
/// - Grand Canal runs along the `60°`/`240°` axis (`FRAC_PI_3`), offset perpendicular by `+7.0`,
///   with open timber lock gates at the SE (`(+4.5, +21.5)`) and NW (`(-16.5, -14.8)`) ends.
const MARIB_MOUTH: [f32; 2] = [0.0, 21.0];
const MARIB_HALF_WIDTH: f32 = 1.8;
const CANAL_SE_MOUTH: [f32; 2] = [4.0, 20.8];
const CANAL_NW_MOUTH: [f32; 2] = [-16.2, -14.2];
const CANAL_HALF_WIDTH: f32 = 2.1;

/// Edge kind around a known hex: river along the edge, or Coast/Ocean in the known neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeWater {
    River,
    Sea,
}

fn water_edges(sight: &Sight, tile: u32) -> [Option<EdgeWater>; 6] {
    let Some((_, _, own_river)) = sight.tile(tile) else {
        return [None; 6];
    };
    let [w, h] = sight.size;
    std::array::from_fn(|e| {
        let nb = noise::neighbor_index(tile as usize, e, w, h).and_then(|i| sight.tile(i as u32));
        let back = (e + 3) % 6;
        let has_river = (own_river >> e) & 1 == 1 || nb.is_some_and(|t| (t.2 >> back) & 1 == 1);
        if has_river {
            Some(EdgeWater::River)
        } else if matches!(nb, Some((Terrain::Coast | Terrain::Ocean, ..))) {
            Some(EdgeWater::Sea)
        } else {
            None
        }
    })
}

/// Find the closest actual river or sea water point near edge `e` (in local map units from `[cx, cy]`),
/// using `sample(x, y) -> [inland, river_from]`. Falls back to the edge midpoint if no shores exist.
fn edge_target(
    e: usize,
    kind: EdgeWater,
    hint: Option<[f32; 2]>,
    sample: &impl Fn(f32, f32) -> Option<[f32; 2]>,
) -> [f32; 2] {
    let a = e as f32 * FRAC_PI_3;
    let dir = [a.cos(), a.sin()];
    let perp = [-a.sin(), a.cos()];
    let fallback_dist = match kind {
        EdgeWater::River => geom::HEX_W * 0.5 + 1.5,
        EdgeWater::Sea => geom::HEX_W * 0.5 + 4.0,
    };
    let mut best: Option<(f32, [f32; 2])> = None;
    let (along_min, along_max, across_max) = match kind {
        EdgeWater::River => (20, 44, 14),
        EdgeWater::Sea => (16, 48, 12),
    };
    let goal = hint.unwrap_or([dir[0] * fallback_dist, dir[1] * fallback_dist]);
    for along_i in (along_min..=along_max).step_by(2) {
        let along = along_i as f32;
        for across_i in (-across_max..=across_max).step_by(2) {
            let across = across_i as f32;
            let p = [
                dir[0] * along + perp[0] * across,
                dir[1] * along + perp[1] * across,
            ];
            let Some([inland, river]) = sample(p[0], p[1]) else {
                continue;
            };
            let wet = match kind {
                EdgeWater::River => river < 0.0,
                EdgeWater::Sea => inland < -1.0,
            };
            if !wet {
                continue;
            }
            let d = (p[0] - goal[0]).hypot(p[1] - goal[1]);
            if best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, p));
            }
        }
    }
    if let Some((_, p)) = best {
        // Extend slightly into the river/sea so the carved channel merges with zero bank gap.
        let push = match kind {
            EdgeWater::River => 2.5,
            EdgeWater::Sea => 4.5,
        };
        let base = hint.unwrap_or([0.0, 0.0]);
        let [dx, dy] = [p[0] - base[0], p[1] - base[1]];
        let len = dx.hypot(dy).max(1.0);
        [p[0] + dx / len * push, p[1] + dy / len * push]
    } else {
        [dir[0] * fallback_dist, dir[1] * fallback_dist]
    }
}

/// Compute the orientation and connecting channel(s) for a landmark on `tile`.
/// `sample(dx, dy)` takes local offsets from the hex centre and returns `Some([inland, river_from])`
/// when shore data is available at that known point, or `None` otherwise.
pub fn facing(
    sight: &Sight,
    mark: &Landmark,
    sample: impl Fn(f32, f32) -> Option<[f32; 2]>,
) -> Option<Facing> {
    if mark.2 != 0 || !joins_water(mark.1) {
        return None;
    }
    let edges = water_edges(sight, mark.0);
    let rivers: Vec<usize> = (0..6)
        .filter(|&e| edges[e] == Some(EdgeWater::River))
        .collect();
    let seas: Vec<usize> = (0..6)
        .filter(|&e| edges[e] == Some(EdgeWater::Sea))
        .collect();
    if rivers.is_empty() && seas.is_empty() {
        return None;
    }

    match mark.1 {
        BuildingKind::MaribDam => {
            // Dams prefer rivers over the sea, and among ties prefer south-facing edges so the
            // three-arch spillway faces the default north-up camera.
            let (kind, pool) = if !rivers.is_empty() {
                (EdgeWater::River, &rivers)
            } else {
                (EdgeWater::Sea, &seas)
            };
            let best_e = *pool
                .iter()
                .min_by(|&&a, &&b| {
                    let score = |e: usize| wrap_pi(e as f32 * FRAC_PI_3 - FRAC_PI_2).abs();
                    score(a).total_cmp(&score(b)).then_with(|| a.cmp(&b))
                })
                .unwrap();
            let target = edge_target(best_e, kind, None, &sample);
            let turn = wrap_pi(target[1].atan2(target[0]) - FRAC_PI_2);
            let from = rotate(MARIB_MOUTH, turn);
            let to = edge_target(best_e, kind, Some(from), &sample);
            let flow = (to[1] - from[1]).atan2(to[0] - from[0]);
            Some(Facing {
                turn,
                channels: [
                    Some(Channel {
                        from,
                        to,
                        half_width: if kind == EdgeWater::Sea {
                            MARIB_HALF_WIDTH + 0.3
                        } else {
                            MARIB_HALF_WIDTH
                        },
                        flow,
                        sea: kind == EdgeWater::Sea,
                    }),
                    None,
                ],
            })
        }
        BuildingKind::GrandCanal => {
            // Prefer an opposite pair of water edges (180° apart) so both lock gates join water;
            // otherwise orient the nearer lock gate to the primary water edge (rivers before sea)
            // with minimal rotation from the default north-up view.
            let all_water: Vec<(usize, EdgeWater)> =
                (0..6).filter_map(|e| edges[e].map(|k| (e, k))).collect();
            let opposite_pair = all_water.iter().find_map(|&(e, k)| {
                let opp = (e + 3) % 6;
                edges[opp].map(|ok| (e, k, opp, ok))
            });
            let (e1, k1, opp_hint) = if let Some((e, k, opp, ok)) = opposite_pair {
                (e, k, Some((opp, ok)))
            } else {
                let (kind, pool) = if !rivers.is_empty() {
                    (EdgeWater::River, &rivers)
                } else {
                    (EdgeWater::Sea, &seas)
                };
                // Pick the edge facing the heart of the water (for a multi-edge coastline, prefer
                // an interior coast edge flanked by sea rather than a grazing tangent edge), then
                // the smallest rotation for either lock gate (60° or 240°).
                let best_e = *pool
                    .iter()
                    .min_by(|&&a, &&b| {
                        let interior_penalty = |e: usize| -> u8 {
                            if kind != EdgeWater::Sea {
                                return 0;
                            }
                            let left = edges[(e + 5) % 6] == Some(EdgeWater::Sea);
                            let right = edges[(e + 1) % 6] == Some(EdgeWater::Sea);
                            2 - u8::from(left) - u8::from(right)
                        };
                        let min_rot = |e: usize| {
                            let ang = e as f32 * FRAC_PI_3;
                            wrap_pi(ang - FRAC_PI_3)
                                .abs()
                                .min(wrap_pi(ang - (FRAC_PI_3 + PI)).abs())
                        };
                        interior_penalty(a)
                            .cmp(&interior_penalty(b))
                            .then_with(|| min_rot(a).total_cmp(&min_rot(b)))
                            .then_with(|| a.cmp(&b))
                    })
                    .unwrap();
                (best_e, kind, None)
            };

            let target1 = edge_target(e1, k1, None, &sample);
            let ang1 = target1[1].atan2(target1[0]);
            let turn_se = wrap_pi(ang1 - FRAC_PI_3);
            let turn_nw = wrap_pi(ang1 - (FRAC_PI_3 + PI));
            let (turn, primary_mouth, other_mouth) = if turn_se.abs() <= turn_nw.abs() {
                (turn_se, CANAL_SE_MOUTH, CANAL_NW_MOUTH)
            } else {
                (turn_nw, CANAL_NW_MOUTH, CANAL_SE_MOUTH)
            };

            let from1 = rotate(primary_mouth, turn);
            let to1 = edge_target(e1, k1, Some(from1), &sample);
            let flow1 = (to1[1] - from1[1]).atan2(to1[0] - from1[0]);
            let ch1 = Channel {
                from: from1,
                to: to1,
                half_width: CANAL_HALF_WIDTH,
                flow: flow1,
                sea: k1 == EdgeWater::Sea,
            };

            // Connect the opposite lock gate too only when water lies nearly straight ahead of it
            // (so the channel never bends sharply sideways off the canal's axis).
            let from2 = rotate(other_mouth, turn);
            let opp_axis = wrap_pi(ang1 + PI);
            let second_edge = opp_hint.or_else(|| {
                all_water
                    .iter()
                    .copied()
                    .filter(|&(e, _)| {
                        e != e1 && wrap_pi(e as f32 * FRAC_PI_3 - opp_axis).abs() < 0.55
                    })
                    .min_by(|&(a, _), &(b, _)| {
                        wrap_pi(a as f32 * FRAC_PI_3 - opp_axis)
                            .abs()
                            .total_cmp(&wrap_pi(b as f32 * FRAC_PI_3 - opp_axis).abs())
                    })
            });
            let ch2 = second_edge.map(|(e2, k2)| {
                let to2 = edge_target(e2, k2, Some(from2), &sample);
                let flow2 = (from2[1] - to2[1]).atan2(from2[0] - to2[0]);
                Channel {
                    from: from2,
                    to: to2,
                    half_width: CANAL_HALF_WIDTH,
                    flow: flow2,
                    sea: k2 == EdgeWater::Sea,
                }
            });

            Some(Facing {
                turn,
                channels: [Some(ch1), ch2],
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack::Pack;

    #[test]
    fn a_landmark_may_stand_on_land_nobody_has_explored() {
        let sight =
            r#"{"format":8,"seat":1,"size":[2,1],"tiles":[["Plains",true,0],null],"wonders":[]}"#;
        let sight = Sight::read(sight).unwrap();
        let read = |json| read(json, &sight);
        let two = read(r#"[1,[[0,"MaribDam"],[1,"GrandCanal"]]]"#).unwrap();
        assert_eq!(two[1], Landmark(1, BuildingKind::GrandCanal, 0));
        for wrong in [
            r#"[2,[[0,"MaribDam"]]]"#,
            r#"[1,[[2,"MaribDam"]]]"#,
            r#"[1,[[1,"MaribDam"],[0,"GrandCanal"]]]"#,
            r#"[1,[[0,"Atlantis"]]]"#,
            r#"[1,[[0,"Granary"]]]"#,
            r#"[1,[[0,"MaribDam",4]]]"#,
        ] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        assert_eq!(two[0].pack(), "landmark-maribdam");
        assert_eq!(two[0].model(false), "plot");
        let begun = read(r#"[1,[[0,"MaribDam",1],[1,"Fab18",3]]]"#).unwrap();
        assert_eq!(begun[1].pack(), "landmark-site");
        assert_eq!(begun[0].model(true), "early-1-land");
        assert_eq!(begun[1].model(false), "modern-3-plot");
        assert!(two[0].wet() && !begun[0].wet());
    }

    /// The shader moves what is marked, water by the first byte and boats by the last, so what must hold still must have no mark.
    #[test]
    fn only_the_wonders_with_water_are_marked_and_never_their_plots() {
        for kind in [
            BuildingKind::MaribDam,
            BuildingKind::GreatLibrary,
            BuildingKind::GrandCanal,
            BuildingKind::VenetianArsenal,
            BuildingKind::BletchleyPark,
            BuildingKind::Fab18,
            BuildingKind::SuezCanal,
            BuildingKind::HighlandParkFordPlant,
            BuildingKind::KennedySpaceCenter,
            BuildingKind::YamRelayStation,
        ] {
            let mark = Landmark(0, kind, 0);
            let pack = Pack::named(&mark.pack(), &crate::board::pack::files(&mark.pack())).unwrap();
            for (name, model) in &pack.models {
                for level in &model.levels {
                    let corners =
                        &pack.corners[level.corners.start as usize..][..level.corners.len()];
                    let marks: std::collections::BTreeSet<_> =
                        corners.iter().map(|c| c.extra[0]).collect();
                    let wet = marks.iter().any(|&m| m > 0);
                    let rides = corners.iter().any(|c| c.extra[3] > 0) && pack.round.is_some();
                    use BuildingKind::*;
                    let boats = matches!(kind, GrandCanal | VenetianArsenal) && name == "land";
                    assert_eq!(rides, boats, "{kind:?} {name}");
                    assert_eq!(wet, mark.wet() && name == "land", "{kind:?} {name}");
                    // A mark that changed inside a triangle would turn the water round.
                    let own =
                        &pack.indices[level.indices.start as usize..level.indices.end as usize];
                    let whole = own.as_chunks::<3>().0.iter().all(|t| {
                        let [a, b, c] = t.map(|i| corners[usize::from(i)].extra[0]);
                        a == b && b == c
                    });
                    assert!(whole, "{kind:?} {name}");
                }
            }
        }
    }

    #[test]
    fn water_wonders_orient_to_adjacent_river_or_sea_and_stay_default_inland() {
        // 3x3 map: centre is tile 4 (col 1, row 1).
        let make_sight = |tiles: [Option<(&str, bool, u8)>; 9]| {
            let tiles: Vec<_> = tiles
                .into_iter()
                .map(|t| t.map(|(n, l, r)| serde_json::json!([n, l, r])))
                .collect();
            let json = serde_json::json!({
                "format": super::super::packets::FORMAT,
                "seat": 0,
                "size": [3, 3],
                "tiles": tiles,
                "wonders": []
            });
            Sight::read(&json.to_string()).unwrap()
        };

        // 1. Inland: no water -> None (default turn 0, no channel).
        let dry = make_sight([Some(("Plains", true, 0)); 9]);
        assert!(facing(&dry, &Landmark(4, BuildingKind::MaribDam, 0), |_, _| None).is_none());
        assert!(facing(&dry, &Landmark(4, BuildingKind::GrandCanal, 0), |_, _| None).is_none());

        // 2. Unexplored tile: never rotates or opens a channel, even if neighbours are Coast.
        let mut hidden = [Some(("Coast", true, 0)); 9];
        hidden[4] = None;
        let unseen = make_sight(hidden);
        assert!(
            facing(&unseen, &Landmark(4, BuildingKind::MaribDam, 0), |_, _| {
                None
            })
            .is_none()
        );

        // 3. Under construction (stage > 0): stays unrotated.
        let mut with_river = [Some(("Plains", true, 0)); 9];
        with_river[4] = Some(("Plains", true, 1 << 0)); // East river edge
        let river_east = make_sight(with_river);
        assert!(
            facing(
                &river_east,
                &Landmark(4, BuildingKind::MaribDam, 2),
                |_, _| None
            )
            .is_none()
        );

        // 4. Marib Dam beside an East river (edge 0 = 0°): rotates -90° so south outflow faces East.
        let f = facing(
            &river_east,
            &Landmark(4, BuildingKind::MaribDam, 0),
            |_, _| None,
        )
        .unwrap();
        assert!((f.turn - (-FRAC_PI_2)).abs() < 0.05, "turn={}", f.turn);
        let ch = f.channels[0].unwrap();
        assert!(!ch.sea);
        assert!(ch.from[0] > 18.0 && ch.to[0] > ch.from[0], "{ch:?}");
        assert!(f.channels[1].is_none());

        // 5. Marib Dam beside Coast to the West (tile 3 is Coast): rotates +90° so outflow faces West.
        let mut west_coast = [Some(("Plains", true, 0)); 9];
        west_coast[3] = Some(("Coast", true, 0));
        let coast = make_sight(west_coast);
        let fc = facing(&coast, &Landmark(4, BuildingKind::MaribDam, 0), |_, _| None).unwrap();
        assert!((fc.turn - FRAC_PI_2).abs() < 0.05, "turn={}", fc.turn);
        let ch = fc.channels[0].unwrap();
        assert!(ch.sea);
        assert!(ch.from[0] < -18.0 && ch.to[0] < ch.from[0], "{ch:?}");

        // 6. Grand Canal beside opposite water edges (East river + West Coast): connects BOTH ends.
        let mut both = [Some(("Plains", true, 0)); 9];
        both[3] = Some(("Coast", true, 0));
        both[4] = Some(("Plains", true, 1 << 0));
        let canal_both = make_sight(both);
        let fg = facing(
            &canal_both,
            &Landmark(4, BuildingKind::GrandCanal, 0),
            |_, _| None,
        )
        .unwrap();
        assert!(
            fg.channels[0].is_some() && fg.channels[1].is_some(),
            "{fg:?}"
        );

        // 7. Place::turned rotates standing coordinates clockwise.
        let p = Place([0.0, 10.0], 5.0).turned(-FRAC_PI_2);
        assert!((p.0[0] - 10.0).abs() < 1e-4 && p.0[1].abs() < 1e-4 && p.1 == 5.0);
    }
}
