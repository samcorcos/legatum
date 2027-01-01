//! Which mountain ranges are high ones, of dark, broken stone with snow on top. All of a range is of one kind, and every seat that
//! knows the same land sees the same one: only land the seat knows counts, and which row of the map it lies in. As the seat
//! learns more of a range it can become a high one. One that the player looks at turns only once it is out of view, and none is
//! high before its stone is here (`PACK` in cliff.rs).
use super::{geom, packets::Sight};
use crate::noise::neighbor_index;
use std::collections::BTreeMap;

/// The looks of the mountains of a range. A lone mountain has one of `LOOKS` in lone.rs.
pub const BROWN: u8 = 8;
/// The largest ranges' and cold country's.
pub const HIGH: u8 = 9;

/// From so many mountains on a range is high, whatever the land.
const LARGE: usize = 10;
/// From so many on it is high if it reaches cold country: the top or bottom fifth of the map, so far from the middle in percent.
const COLD: (usize, i32) = (3, 60);

/// How a kind differs from the brown one: how high it stands and how steep its sides are, how deep its gullies are cut, and
/// how much of it is scanned rock (cliff.rs), which also has more snow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub tall: f32,
    pub fall: f32,
    pub carve: f32,
    pub cliff: f32,
}

pub fn shape(look: u8) -> Shape {
    let [tall, fall, carve, cliff] = match look {
        HIGH => [1.2, 1.15, 0.8, 1.],
        _ => [1., 1., 1., 0.],
    };
    Shape {
        tall,
        fall,
        carve,
        cliff,
    }
}

impl Shape {
    /// The one between some, by weight.
    pub fn between(parts: impl Iterator<Item = (Shape, f32)>) -> Shape {
        let mut sum = [0f32; 5];
        for (s, w) in parts {
            for (sum, v) in sum.iter_mut().zip([s.tall, s.fall, s.carve, s.cliff, 1.]) {
                *sum += v * w;
            }
        }
        let [tall, fall, carve, cliff] = [0, 1, 2, 3].map(|k| sum[k] / sum[4]);
        Shape {
            tall,
            fall,
            carve,
            cliff,
        }
    }
}

/// Every range the seat knows, each with its kind. `peak` tells of the known mountains.
pub fn ranges(sight: &Sight, peak: impl Fn(usize) -> bool) -> Vec<(Vec<u32>, u8)> {
    let [w, h] = sight.size;
    let next = |i: u32| (0..6).filter_map(move |e| neighbor_index(i as usize, e, w, h));
    let mut taken = vec![false; sight.tiles.len()];
    let mut out = Vec::new();
    for first in 0..sight.tiles.len() {
        if taken[first] || !peak(first) {
            continue;
        }
        taken[first] = true;
        let mut range = vec![first as u32];
        let mut cold = false;
        let mut k = 0;
        while k < range.len() {
            let row = range[k] as i32 / w;
            cold |= 100 * (2 * row - (h - 1)).abs() >= COLD.1 * (h - 1);
            for i in next(range[k]) {
                if peak(i) && !std::mem::replace(&mut taken[i], true) {
                    range.push(i as u32);
                }
            }
            k += 1;
        }
        if range.len() < 2 {
            continue;
        }
        let kind = match range.len() {
            n if n >= LARGE || n >= COLD.0 && cold => HIGH,
            _ => BROWN,
        };
        out.push((range, kind));
    }
    out
}

/// The high ranges that do not show it yet.
pub type Due = Vec<Vec<u32>>;

/// Give every mountain of a range its look. One that had another before, `old`, keeps that, and what was found of its range takes
/// it on. None is ever higher than what the seat knows now makes it, or a turn taken back would tell of mountains that are
/// hidden again. Without the stone, `cliff`, none is high.
pub fn hold(
    ranges: Vec<(Vec<u32>, u8)>,
    old: &BTreeMap<u32, u8>,
    looks: &mut BTreeMap<u32, u8>,
    cliff: bool,
) -> Due {
    let mut due = vec![];
    for (range, kind) in ranges {
        let was = |i: &u32| old.get(i).copied().filter(|&l| l >= BROWN);
        let shown = range.iter().filter_map(was).max();
        let most = if cliff { kind } else { BROWN };
        for i in &range {
            looks.insert(*i, was(i).or(shown).unwrap_or(kind).min(most));
        }
        if range.iter().any(|i| looks[i] != kind) {
            due.push(range);
        }
    }
    due
}

/// How far from the middle of a mountain's hex anything reaches that its kind changes: its foot, and its shadow.
pub const AROUND: f32 = 2.5 * geom::HEX_W;

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::{Terrain, types::PlayerId};

    const SIZE: [i32; 2] = [20, 21];

    fn sight(seat: u8, land: impl Fn(i32, i32) -> Option<Terrain>) -> Sight {
        let tiles = (0..SIZE[0] * SIZE[1])
            .map(|i| land(i % SIZE[0], i / SIZE[0]).map(|t| (t, true, 0)))
            .collect();
        Sight {
            format: 1,
            seat: PlayerId(seat),
            size: SIZE,
            tiles,
            wonders: vec![],
            resources: vec![],
        }
    }

    fn all(s: &Sight) -> Vec<(Vec<u32>, u8)> {
        ranges(s, |i| {
            matches!(s.tile(i as u32), Some((Terrain::Mountains, ..)))
        })
    }

    /// The kind of a row of mountains from column 5 on.
    fn kind(row: i32, long: i32, beside: Terrain) -> Option<u8> {
        let s = sight(0, |c, r| {
            let on = r == row && (5..5 + long).contains(&c);
            Some(if on { Terrain::Mountains } else { beside })
        });
        all(&s).first().map(|r| r.1)
    }

    #[test]
    fn size_and_cold_country_tell_the_kind() {
        use Terrain::*;
        assert_eq!(kind(10, 1, Desert), None);
        assert_eq!(kind(10, 9, Grassland), Some(BROWN));
        assert_eq!(kind(10, 9, Tundra), Some(BROWN));
        assert_eq!(kind(10, 10, Desert), Some(HIGH));
        assert_eq!(
            [4, 5, 15, 16].map(|r| kind(r, 3, Plains)),
            [HIGH, BROWN, BROWN, HIGH].map(Some)
        );
        assert_eq!(kind(4, 2, Plains), Some(BROWN));
    }

    #[test]
    fn two_seats_that_know_the_same_land_see_one_kind_and_unknown_land_tells_nothing() {
        // A long range, of which a seat knows the first five mountains.
        let land = |far: Terrain| {
            move |c: i32, r: i32| match (c, r) {
                (10.., 10) => far,
                (5.., 10) => Terrain::Mountains,
                _ => Terrain::Plains,
            }
        };
        let known = |far, seat| {
            let land = land(far);
            sight(seat, move |c, r| (c < 10).then(|| land(c, r)))
        };
        let first = all(&known(Terrain::Mountains, 0));
        assert_eq!(first[0].1, BROWN);
        assert!(first == all(&known(Terrain::Mountains, 3)));
        assert!(first == all(&known(Terrain::Desert, 0)));
        let whole = land(Terrain::Mountains);
        assert_eq!(all(&sight(0, move |c, r| Some(whole(c, r))))[0].1, HIGH);
    }

    #[test]
    fn a_range_is_high_only_with_its_stone_and_while_the_seat_knows_enough_of_it() {
        let range = |long: u32, kind| vec![((0..long).collect::<Vec<_>>(), kind)];
        let given = |ranges, old: &BTreeMap<u32, u8>, cliff| {
            let mut looks = BTreeMap::new();
            let due = hold(ranges, old, &mut looks, cliff);
            (looks, due.len())
        };
        let all = |long: u32, kind| (0..long).map(|i| (i, kind)).collect::<BTreeMap<_, _>>();
        let none = BTreeMap::new();
        assert_eq!(given(range(10, HIGH), &none, true), (all(10, HIGH), 0));
        assert_eq!(given(range(10, HIGH), &none, false), (all(10, BROWN), 1));
        // Found while the player looks at the first five.
        let five = all(5, BROWN);
        assert_eq!(given(range(10, HIGH), &five, true), (all(10, BROWN), 1));
        // A turn taken back.
        let ten = all(10, HIGH);
        assert_eq!(given(range(5, BROWN), &ten, true), (all(5, BROWN), 0));
    }

    #[test]
    fn more_known_land_never_takes_a_kind_down() {
        use crate::noise::rnd;
        for seed in 0..60 {
            let land = |i: usize| match rnd(i as i64, seed, 1) {
                v if v < 0.35 => Terrain::Mountains,
                _ => Terrain::Plains,
            };
            let mut before = BTreeMap::<u32, u8>::new();
            for step in 1..=10 {
                let s = sight(0, |c, r| {
                    let i = (r * SIZE[0] + c) as usize;
                    (rnd(i as i64, seed, 2) < step as f64 / 10.).then(|| land(i))
                });
                for (range, kind) in all(&s) {
                    for i in range {
                        assert!(before.insert(i, kind).is_none_or(|was| was <= kind));
                    }
                }
            }
        }
    }
}
