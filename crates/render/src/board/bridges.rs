//! Bridges: one wherever a road crosses a river, so the player sees at a glance where crossing costs nothing extra.
use super::{land::Land, packets::Sight, plan, relief::smooth, scatter, wonders};
use crate::{geom, noise};

/// The models, and how much water each spans.
const SPANS: [(&str, f32); 5] = [
    ("bridge0", 4.4),
    ("bridge1", 5.4),
    ("bridge2", 6.4),
    ("bridge3", 7.6),
    ("bridge4", 12.3),
];
/// Whatever crosses stands this far over the banks, clear of the parapets.
const OVER: f32 = 2.9;
/// How far a bridge reaches over the bank at either end (`ramp` in tools/art/bridge/build.py).
pub const RAMP: f32 = 3.3;

/// From the middle of a bridge's road to the outer face of its walls (`INNER` and `WALL` there).
const WALLS: f32 = 3.5;

/// How far from the middle of a hex's side a river may wander.
const WANDERS: f32 = 24.;

#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    /// The hex it stands in.
    pub tile: u32,
    pub at: [f32; 2],
    /// Which way its road runs there.
    pub turn: f32,
    pub model: &'static str,
}

impl Bridge {
    /// How far it reaches along the road from its middle.
    pub fn long(&self) -> f32 {
        SPANS.iter().find(|s| s.0 == self.model).map_or(0., |s| s.1) / 2. + RAMP
    }
}

/// A hex's own road in steps of about a quarter of a unit (`from_road` in ground.wgsl): from the middle of side `e` to the
/// one other side it leads to, or else to the middle, which in a town is its square.
pub fn course(
    i: usize,
    w: i32,
    bits: u8,
    e: usize,
    square: Option<[f32; 2]>,
    strays: [f32; 2],
) -> Vec<[f32; 2]> {
    let [x, y] = geom::center(i as i32 % w, i as i32 / w);
    let side = |e: usize| {
        let (sin, cos) = (e as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
        [geom::HEX_W / 2. * cos, geom::HEX_W / 2. * sin]
    };
    let mut others = (0..6).filter(|&o| o != e && bits >> o & 1 == 1);
    // It bends to the one other side it leads to. With more it runs straight to the middle. In a town it has its own way.
    let to = match (others.next(), others.next()) {
        (Some(o), None) => side(o),
        _ => [0.; 2],
    };
    let from = side(e);
    let on = |k: u16| {
        let t = f32::from(k) / 200.;
        let [a, b] = match square {
            Some(square) => {
                let way = plan::road(square, e);
                let (n, t) = (usize::from(k >= 100), (2. * t) % 1. + f32::from(k == 200));
                [0, 1].map(|i| (1. - t) * way[n][i] + t * way[n + 1][i])
            }
            None => {
                let own = [0, 1].map(|n| (1. - t) * (1. - t) * from[n] + t * t * to[n]);
                // The place that `from_road` draws aside to here.
                (0..12).fold(own, |at, _| {
                    let part = scatter::aside(at[0].hypot(at[1]));
                    [0, 1].map(|n| own[n] + part * strays[n])
                })
            }
        };
        [x + a, y + b]
    };
    (0..=200).map(on).collect()
}

/// The part of that road a river may wander to.
fn road_in(
    i: usize,
    w: i32,
    bits: u8,
    e: usize,
    square: Option<[f32; 2]>,
    strays: [f32; 2],
) -> Vec<[f32; 2]> {
    let mut way = course(i, w, bits, e, square, strays);
    let gate = way[0];
    let far = |p: &[f32; 2]| (p[0] - gate[0]).hypot(p[1] - gate[1]) >= WANDERS;
    way.truncate(way.iter().position(far).unwrap_or(way.len()));
    way
}

/// Every bridge on the land the seat knows. `roads` is a byte a hex, a bit for each edge from the east clockwise.
/// `square` is where a hex's town has its square, if one stands there, and `strays` how far any other hex's road strays.
pub fn bridges(
    sight: &Sight,
    land: &Land,
    roads: &[u8],
    square: impl Fn(usize) -> Option<[f32; 2]>,
    strays: impl Fn(usize) -> [f32; 2],
) -> Vec<Bridge> {
    let [w, h] = sight.size;
    let mut out = Vec::new();
    for (i, tile) in sight.tiles.iter().enumerate() {
        let Some((.., river)) = tile else { continue };
        let wonder = land.wonder(i as u32);
        if let Some((from, turn)) = wonder.and_then(|k| wonders::crossing(k, roads[i])) {
            let [x, y] = geom::center(i as i32 % w, i as i32 / w);
            out.push(Bridge {
                tile: i as u32,
                at: [x + from[0], y + from[1]],
                turn,
                model: "bridge4",
            });
        }
        for e in (0..6).filter(|e| roads[i] >> e & 1 == 1) {
            let Some(j) = noise::neighbor_index(i, e, w, h) else {
                continue;
            };
            let other = sight.tile(j as u32);
            let back = (e + 3) % 6;
            let wet = river >> e & 1 == 1 || other.is_some_and(|t| t.2 >> back & 1 == 1);
            // The other hex has the same road, and may have placed its bridge already.
            if !wet || j < i && roads[j] >> back & 1 == 1 {
                continue;
            }
            // Only over known land: whatever lies under the rest is not for the seat to see.
            let mut way = road_in(i, w, roads[i], e, square(i), strays(i));
            let gate = way.len() - 1;
            way.reverse();
            if other.is_some() {
                way.extend(
                    road_in(j, w, roads[j], back, square(j), strays(j))
                        .into_iter()
                        .skip(1),
                );
            }
            let water: Vec<bool> = way
                .iter()
                .map(|p| land.river_from(p[0], p[1]) < 0.)
                .collect();
            let Some(near) = (0..way.len())
                .filter(|&k| water[k])
                .min_by_key(|&k| k.abs_diff(gate))
            else {
                continue;
            };
            let first = (0..near).rfind(|&k| !water[k]).map_or(0, |k| k + 1);
            let last = (near..way.len()).find(|&k| !water[k]).unwrap_or(way.len()) - 1;
            let apart = |a: usize, b: usize| {
                let ([ax, ay], [bx, by]) = (way[a], way[b]);
                [bx - ax, by - ay]
            };
            let [dx, dy] = apart(first, last);
            let span = dx.hypot(dy);
            let middle = (first + last) / 2;
            let [dx, dy] = apart(middle.saturating_sub(6), (middle + 6).min(way.len() - 1));
            let (col, row) = geom::tile_at(way[middle][0], way[middle][1]);
            let wide = SPANS.iter().find(|s| s.1 >= span).or(SPANS.last());
            out.extend(wide.map(|(model, _)| Bridge {
                tile: (row * w + col) as u32,
                at: way[middle],
                turn: dy.atan2(dx),
                model,
            }));
        }
    }
    out
}

/// How far a piece with this base is lifted over the banks as it crosses a bridge: only as far as the stone under its base
/// asks for, so that a piece beside a bridge keeps to the ground.
pub fn lift(bridges: &[Bridge], [x, y]: [f32; 2], base: f32) -> f32 {
    let up = |b: &Bridge| {
        let (sin, cos) = b.turn.sin_cos();
        let [dx, dy] = [x - b.at[0], y - b.at[1]];
        let [along, across] = [dx * cos + dy * sin, dy * cos - dx * sin].map(f32::abs);
        let clear = (across - WALLS).max(0.);
        if clear >= base {
            return 0.;
        }
        // How near the bridge's middle its base comes, on the line of the nearer wall.
        let near = along - (base * base - clear * clear).sqrt();
        let half = SPANS.iter().find(|s| s.0 == b.model).map_or(0., |s| s.1) / 2.;
        // Whole over the crown, then down as the walls slope to the end of the ramp.
        let slope = 1. - smooth(half - 0.5, half + RAMP, near);
        OVER * slope * smooth(0., 2., base - clear)
    };
    bridges.iter().map(up).fold(0., f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::types::{PlayerId, Terrain};

    /// Six hexes by four with a river down the edge between the third and the fourth of each row's first two.
    fn board(known: impl Fn(usize) -> bool) -> (Sight, Land) {
        let edge = |i: usize| match i {
            8 => 0b000001,
            9 => 0b001000,
            _ => 0,
        };
        let tile = |i| known(i).then(|| (Terrain::Plains, true, edge(i)));
        let sight = Sight {
            format: 1,
            seat: PlayerId(0),
            size: [6, 4],
            tiles: (0..24).map(tile).collect(),
            wonders: vec![],
            resources: vec![],
        };
        let mut land = Land::default();
        land.see(sight.clone());
        let [x, _] = geom::center(2, 1);
        let middle = x + geom::HEX_W / 2.;
        let texel = |k: usize| {
            let at = (k % 210) as f32 * 2. + 1. - geom::HEX_W / 2.;
            let inside = (1.8 - (at - middle).abs()).max(-8.);
            [255, (128. + 16. * inside) as u8, 0, 58]
        };
        let texels: Vec<u8> = (0..210 * 120).flat_map(texel).collect();
        land.shores([210, 120], [0, 0, 210, 120], &texels).unwrap();
        land.raise(usize::MAX);
        (sight, land)
    }

    #[test]
    fn a_road_over_a_river_gets_one_bridge_in_the_middle_of_the_water() {
        let (sight, land) = board(|_| true);
        let mut roads = [0u8; 24];
        assert!(bridges(&sight, &land, &roads, |_| None, |_| [0.; 2]).is_empty());
        // A road that stays on its bank needs none.
        (roads[8], roads[7]) = (0b001000, 0b000001);
        assert!(bridges(&sight, &land, &roads, |_| None, |_| [0.; 2]).is_empty());
        (roads[8], roads[9]) = (0b001001, 0b001000);
        let all = bridges(&sight, &land, &roads, |_| None, |_| [0.; 2]);
        let [x, y] = geom::center(2, 1);
        let [bridge] = &all[..] else {
            panic!("{all:?}")
        };
        assert!([8, 9].contains(&bridge.tile) && bridge.turn.abs() < 0.01);
        assert!((bridge.at[0] - x - geom::HEX_W / 2.).abs() < 1.);
        assert!((bridge.at[1] - y).abs() < 0.01);
        assert!(land.river_from(bridge.at[0], y) < -1.);
        assert!(lift(&all, bridge.at, 13.) == OVER && lift(&all, [x, y], 13.) == 0.);
    }

    /// Every corner of the walls stays under the flat base of whatever crosses, all the way on and off.
    #[test]
    fn no_base_cuts_into_a_wall() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
        let read = |name: &str| std::fs::read(root.join("bridge").join(name)).unwrap();
        let listed: serde_json::Value = serde_json::from_slice(&read("manifest.json")).unwrap();
        let mesh = read("mesh.v");
        for (model, _) in SPANS {
            let part = &listed["models"][model]["levels"][0]["corners"];
            let [from, count] = [0, 1].map(|n| part[n].as_u64().unwrap() as usize);
            let corners: Vec<[f32; 3]> = mesh[24 * from..24 * (from + count)]
                .as_chunks::<24>()
                .0
                .iter()
                .map(|c| [0, 4, 8].map(|n| f32::from_le_bytes(c[n..n + 4].try_into().unwrap())))
                .collect();
            let all = [Bridge {
                tile: 0,
                at: [0.; 2],
                turn: 0.,
                model,
            }];
            // The bases of the units, from the narrowest to the widest.
            for base in [10.836, 13., 15.62, 18., 20.] {
                for step in 0..180 {
                    for aside in [-1.5, 0., 1.5] {
                        let at = [step as f32 * 0.25, aside];
                        let up = lift(&all, at, base);
                        let under = |c: &&[f32; 3]| (c[0] - at[0]).hypot(c[1] - at[1]) < base;
                        // The deck's ends lie a little under the bank, and a piece on the bank stands on the land.
                        let high = corners
                            .iter()
                            .filter(under)
                            .map(|c| c[2])
                            .fold(0., f32::max);
                        assert!(up >= high, "{model} {base} {at:?}: {up} under {high}");
                    }
                }
            }
        }
    }

    /// Only a base that lies over the stone is lifted, whichever way the bridge runs, and never by a jump.
    #[test]
    fn a_piece_beside_a_bridge_keeps_to_the_ground() {
        let bridge = |at, turn, model| Bridge {
            tile: 0,
            at,
            turn,
            model,
        };
        for (model, span) in SPANS {
            for turn in [0., 0.7, 2.3] {
                let (sin, cos) = f32::sin_cos(turn);
                let all = [bridge([5., -9.], turn, model)];
                let at = |along: f32, across: f32| {
                    let [x, y] = [along * cos - across * sin, along * sin + across * cos];
                    lift(&all, [5. + x, y - 9.], 20.)
                };
                assert!(at(0., 0.) > 0.999 * OVER);
                for across in [23.51, 25., -25., 40.] {
                    assert!((0..60).all(|n| at(n as f32 * 0.5, across) == 0.));
                }
                assert!(at(20. + span / 2. + RAMP + 0.01, 0.) == 0.);
                for (a, b) in (0..80).flat_map(|a| (0..60).map(move |b| (a, b))) {
                    let [a, b] = [a, b].map(|n| n as f32 * 0.5);
                    let step = (at(a + 0.1, b) - at(a, b)).abs();
                    let aside = (at(a, b + 0.1) - at(a, b)).abs();
                    assert!(step < 0.3 && aside < 0.6, "{model} {a} {b}: {step} {aside}");
                }
            }
        }
        // One it is clear of changes nothing about the one it crosses.
        let one = [bridge([0.; 2], 0., "bridge2")];
        let two = [one[0].clone(), bridge([0., 26.], 0., "bridge4")];
        for x in 0..60 {
            let at = [x as f32 * 0.5, 0.];
            assert_eq!(lift(&one, at, 20.), lift(&two, at, 20.));
        }
    }

    /// Packets as the web page writes them: a road over a river on each side of one hex.
    #[test]
    fn a_road_the_page_sends_over_a_river_on_any_side_gets_its_bridge() {
        #[derive(serde::Deserialize)]
        struct Ford {
            direction: usize,
            from: i32,
            land: serde_json::Value,
            roads: Vec<u8>,
        }
        let fords: Vec<Ford> =
            serde_json::from_str(include_str!("../../tests/fixtures/board-fords.json")).unwrap();
        assert_eq!(fords.len(), 6);
        for f in fords {
            let sight = Sight::read(&f.land.to_string()).unwrap();
            let [w, _] = sight.size;
            let here = legatum_core::hex::Hex::new(f.from % w - f.from / w / 2, f.from / w);
            let [a, b] = [here, here.neighbor(f.direction)]
                .map(|h| geom::center(h.q + h.r.div_euclid(2), h.r));
            // The water runs along the side between the two hexes, by the engine's count.
            let middle = [0, 1].map(|n| (a[n] + b[n]) / 2.);
            let across = |p: [f32; 2]| {
                let [x, y] = [0, 1].map(|n| (p[n] - middle[n]) * (b[n] - a[n]) / geom::HEX_W);
                (x + y).abs()
            };
            let texel = |k: usize| {
                let at = [k % 172, k / 172].map(|n| n as f32 * 2. + 1.);
                let inside = 1.8 - across([at[0] - geom::HEX_W / 2., at[1] - geom::HEX_SIZE]);
                [255, (128. + 16. * inside.max(-8.)) as u8, 0, 58]
            };
            let texels: Vec<u8> = (0..172 * 144).flat_map(texel).collect();
            let mut land = Land::default();
            land.see(sight.clone());
            land.shores([172, 144], [0, 0, 172, 144], &texels).unwrap();
            land.raise(usize::MAX);
            let all = bridges(&sight, &land, &f.roads, |_| None, |_| [0.; 2]);
            let [bridge] = &all[..] else {
                panic!("direction {}: {all:?}", f.direction)
            };
            let [x, y] = bridge.at;
            assert!((x - middle[0]).hypot(y - middle[1]) < 1.5 && land.river_from(x, y) < -1.);
        }
    }

    #[test]
    fn a_road_into_the_unknown_reads_only_the_known_bank() {
        let (sight, land) = board(|i| i != 9);
        let mut roads = [0u8; 24];
        roads[8] = 1;
        let all = bridges(&sight, &land, &roads, |_| None, |_| [0.; 2]);
        assert_eq!(all.len(), 1);
        let (col, row) = geom::tile_at(all[0].at[0], all[0].at[1]);
        assert_eq!((col, row, all[0].tile), (2, 1, 8));
    }
}
