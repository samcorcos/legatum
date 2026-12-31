//! The board's own shoreline. The page's shores follow the hexes, a scallop to each, which reads as a row of copies. Here
//! they run on over the hexes in headlands and bays. Round its middle every hex keeps what it is: land for a unit to stand
//! on, or open water. Only what the page tells is read, so the line says nothing about land the seat does not know. Near a
//! river the page's own line stays, and its mouth with it.
use super::relief::{smooth, swell};
use super::{geom, land::CLEAR_OF_SEA};

/// Units to a texel.
const PITCH: f32 = 2.;
/// How far off, in texels, what the page tells can move the line.
pub const REACH: usize = 34;
/// How many texels each pass of the blur takes in to either side, and how many passes there are. Together they are wider than
/// a hex's own edge, or a straight coast keeps one scallop to a hex.
const SOFT: usize = 8;
const PASSES: usize = 3;
/// The land and the water round a hex's middle that no bay or headland takes, in map units.
const LAND: f32 = 23.5;
const WATER: f32 = 21.;
/// Where the page's line is told as far off the shore as it can be.
const FULL: f32 = 15.5;
/// Where less than this share of the land round a place is known, it has no line.
const FEW: f32 = 0.02;
/// How many texels past known land its own shores run on, for whatever reads them between two texels or looks a little about
/// itself.
const MARGIN: usize = 4;
/// What lies past that: land far from any water.
const NOTHING: [u8; 4] = [255, 0, 0, 0];

/// Put something in the texels that are not `seen`, `wide` to a row, from those that are and from nothing else.
fn run_on(texels: &mut [[u8; 4]], seen: &[bool], wide: usize) {
    const ROUND: [[isize; 2]; 8] = [
        [1, 0],
        [0, 1],
        [-1, 0],
        [0, -1],
        [1, 1],
        [-1, 1],
        [-1, -1],
        [1, -1],
    ];
    let high = seen.len() / wide;
    let beside = |n: usize| {
        ROUND.into_iter().filter_map(move |[i, j]| {
            let i = (n % wide).checked_add_signed(i).filter(|i| *i < wide)?;
            let j = (n / wide).checked_add_signed(j).filter(|j| *j < high)?;
            Some(j * wide + i)
        })
    };
    let mut full = seen.to_vec();
    for (texel, seen) in texels.iter_mut().zip(seen) {
        if !seen {
            *texel = NOTHING;
        }
    }
    let edge = |n: &usize| seen[*n] && beside(*n).any(|m| !seen[m]);
    let mut last: Vec<usize> = (0..seen.len()).filter(edge).collect();
    for _ in 0..MARGIN {
        let mut next: Vec<usize> = last.iter().flat_map(|&n| beside(n)).collect();
        next.retain(|&n| !full[n]);
        next.sort_unstable();
        next.dedup();
        // Each takes the first full one round it, in an order that is the same wherever the part begins.
        let new: Vec<_> = (next.iter())
            .filter_map(|&n| beside(n).find(|&m| full[m]).map(|m| texels[m]))
            .collect();
        for (&n, texel) in next.iter().zip(new) {
            texels[n] = texel;
            full[n] = true;
        }
        last = next;
    }
}

/// The greater of two, passing from one to the other on a curve, so that a hex's guard leaves no arc of its own in the line.
fn over(a: f32, b: f32) -> f32 {
    let k = (1. - (a - b).abs() / 9.).max(0.);
    a.max(b) + k * k * 9. / 4.
}

/// A blur along the rows, then along the columns. It adds up whole numbers and divides nothing, so a part of the map done alone
/// comes out as the whole map does, to the last bit.
fn soften(field: &mut Vec<i64>, w: usize, h: usize) {
    for (count, length, step, next) in [(h, w, 1, w), (w, h, w, 1)] {
        let mut out = vec![0; field.len()];
        for row in 0..count {
            let at = |k: usize| field[row * next + k.min(length - 1) * step];
            let mut sum = (0..=SOFT).map(at).sum::<i64>() + SOFT as i64 * at(0);
            for k in 0..length {
                out[row * next + k * step] = sum;
                sum += at(k + SOFT + 1) - at(k.saturating_sub(SOFT));
            }
        }
        *field = out;
    }
}

/// The shores of a rectangle of texels, `size` of them on the whole map, from what the page told of the hexes the seat knows.
/// What it says of any other hex is not read, whatever it is.
pub fn run(
    page: &[[u8; 4]],
    size: [usize; 2],
    [x, y, w, h]: [usize; 4],
    known: impl Fn(i32, i32) -> bool,
) -> Vec<[u8; 4]> {
    let [x0, y0] = [x.saturating_sub(REACH), y.saturating_sub(REACH)];
    let [x1, y1] = [(x + w + REACH).min(size[0]), (y + h + REACH).min(size[1])];
    let [wide, high] = [x1 - x0, y1 - y0];
    let inland = |t: [u8; 4]| (f32::from(t[0]) - 128.) / 8.;
    let every = || (y0..y1).flat_map(|j| (x0..x1).map(move |i| (i, j)));
    let at = |i: usize, j: usize| {
        [
            PITCH * i as f32 + 1. - geom::HEX_W / 2.,
            PITCH * j as f32 + 1. - geom::HEX_SIZE,
        ]
    };
    let seen: Vec<bool> = every()
        .map(|(i, j)| {
            let [px, py] = at(i, j);
            let (col, row) = geom::tile_at(px, py);
            known(col, row)
        })
        .collect();
    let mut page: Vec<_> = every().map(|(i, j)| page[j * size[0] + i]).collect();
    if seen.iter().any(|seen| !seen) {
        run_on(&mut page, &seen, wide);
    }
    let told = |i: usize, j: usize| page[(j - y0) * wide + i - x0];
    let mut out: Vec<_> = (y..y + h)
        .flat_map(|j| (x..x + w).map(move |i| (i, j)))
        .map(|(i, j)| told(i, j))
        .collect();
    let told_of = |of: &dyn Fn([u8; 4]) -> i64| -> Vec<i64> {
        let texels = every().zip(&seen);
        texels
            .map(|((i, j), seen)| if *seen { of(told(i, j)) } else { 0 })
            .collect()
    };
    // In eighths of a unit, as the page tells it.
    let mut line = told_of(&|t| i64::from(t[0]) - 128);
    let full = (8. * FULL) as i64;
    let all = |is: &dyn Fn(i64) -> bool| line.iter().zip(&seen).all(|(v, seen)| !seen || is(*v));
    if all(&|v| v > full) || all(&|v| v < -full) {
        return out;
    }
    let mut river = told_of(&|t| i64::from(t[3] > 0));
    // How much of what is blurred together at a place is known: the rest counts for nothing.
    let mut share = told_of(&|_| 1);
    let level = |field: &[i64], share: &[i64], unit: f64| -> Vec<f32> {
        let each = field.iter().zip(share);
        each.map(|(v, share)| (*v as f64 / (unit * (*share).max(1) as f64)) as f32)
            .collect()
    };
    let mut rivers = vec![];
    for pass in 0..PASSES {
        soften(&mut line, wide, high);
        soften(&mut share, wide, high);
        if pass == 0 {
            soften(&mut river, wide, high);
            rivers = level(&river, &share, 1.);
        }
    }
    let line = level(&line, &share, 8.);
    let few = (f64::from(FEW) * ((2 * SOFT + 1) as f64).powi(2 * PASSES as i32)) as i64;
    let sample = |u: f32, v: f32| {
        let u = (u - x0 as f32).clamp(0., wide as f32 - 1.001);
        let v = (v - y0 as f32).clamp(0., high as f32 - 1.001);
        let k = v as usize * wide + u as usize;
        let row = |k: usize| line[k] + (line[(k + 1).min(line.len() - 1)] - line[k]) * u.fract();
        row(k) + (row((k + wide).min(line.len() - 1)) - row(k)) * v.fract()
    };
    for (n, t) in out.iter_mut().enumerate() {
        let [i, j] = [x + n % w, y + n / w];
        let far = line[(j - y0) * wide + i - x0];
        // Deep in unknown land there is no line.
        if share[(j - y0) * wide + i - x0] < few {
            continue;
        }
        let free = 1. - smooth(0.02, 0.5, rivers[(j - y0) * wide + i - x0]);
        if far.abs() > FULL || free <= 0. {
            continue;
        }
        let [px, py] = at(i, j);
        // Long bends, and small ones on them.
        let bend = |salt: i32| {
            14. * swell(px / 83., py / 83., salt) + 5. * swell(px / 27., py / 27., salt + 1)
        };
        let out_ = 11. * swell(px / 117., py / 117., 895) + 4. * swell(px / 41., py / 41., 896);
        let mut new =
            sample(i as f32 + bend(891) / PITCH, j as f32 + bend(893) / PITCH) * 1.35 + out_;
        // The middles of the hexes near by, and what the page says lies on them.
        let row = (py / geom::ROW_H).round() as i32;
        for r in row - 1..=row + 1 {
            let col = ((px - geom::center(0, r)[0]) / geom::HEX_W).round() as i32;
            if r < 0 || col < 0 || !known(col, r) {
                continue;
            }
            let [cx, cy] = geom::center(col, r);
            let [u, v] = [
                ((cx + geom::HEX_W / 2.) / PITCH) as usize,
                ((cy + geom::HEX_SIZE) / PITCH) as usize,
            ];
            if !(x0..x1).contains(&u) || !(y0..y1).contains(&v) {
                continue;
            }
            let off = (px - cx).hypot(py - cy);
            // Past this it bounds nothing, and lies beyond `REACH`.
            if off > 36. {
                continue;
            }
            new = if told(u, v)[0] >= 128 {
                over(new, LAND - off)
            } else {
                -over(-new, WATER - off)
            };
        }
        let old = inland(*t);
        let byte = (128. + 8. * (old + (new - old) * free))
            .round()
            .clamp(0., 255.) as u8;
        // Shallow water, as along any coast, where there was land. The way a river runs is no depth.
        if byte < CLEAR_OF_SEA && t[0] >= CLEAR_OF_SEA {
            t[2] = 170;
        } else if byte >= CLEAR_OF_SEA && t[0] < CLEAR_OF_SEA && t[3] > 0 {
            continue;
        }
        t[0] = byte;
    }
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub const HEXES: [i32; 2] = [12, 10];

    /// What a page would tell of this land: how far each texel lies from the nearest hex of the other kind.
    pub fn told(land: impl Fn(i32, i32) -> bool) -> (Vec<[u8; 4]>, [usize; 2]) {
        let size = [390, 290];
        let hexes: Vec<_> = (0..HEXES[1])
            .flat_map(|r| (0..HEXES[0]).map(move |c| [c, r]))
            .map(|[c, r]| (geom::center(c, r), land(c, r)))
            .collect();
        let texel = |n: usize| {
            let at = middle([n % size[0], n / size[0]]);
            let near = |kind| {
                let far = |c: &[f32; 2]| (at[0] - c[0]).hypot(at[1] - c[1]);
                let of = hexes.iter().filter(|h| h.1 == kind).map(|h| far(&h.0));
                of.fold(999f32, f32::min)
            };
            let inland = 0.5 * (near(false) - near(true));
            [(128. + 8. * inland).clamp(0., 255.) as u8, 0, 120, 0]
        };
        ((0..size[0] * size[1]).map(texel).collect(), size)
    }
    fn middle([i, j]: [usize; 2]) -> [f32; 2] {
        [
            PITCH * i as f32 + 1. - geom::HEX_W / 2.,
            PITCH * j as f32 + 1. - geom::HEX_SIZE,
        ]
    }

    #[test]
    fn every_hex_keeps_its_land_or_its_water_round_its_middle() {
        // A ragged coast, an isle of one hex, a pond of one hex and a strait.
        let land = |c: i32, r: i32| match (c, r) {
            (9, 2) => true,
            (2, 7) => false,
            _ => r > 4 + (c % 3) / 2 && c != 7,
        };
        let (page, size) = told(land);
        let new = run(&page, size, [0, 0, size[0], size[1]], |_, _| true);
        assert_ne!(new, page);
        for (n, t) in new.iter().enumerate() {
            let at = middle([n % size[0], n / size[0]]);
            for r in 0..HEXES[1] {
                for c in 0..HEXES[0] {
                    let mid = geom::center(c, r);
                    let off = (at[0] - mid[0]).hypot(at[1] - mid[1]);
                    if land(c, r) {
                        assert!(off > LAND - 1. || t[0] >= 128, "{c} {r}: water {off} off");
                    } else {
                        assert!(off > WATER - 1. || t[0] < 128, "{c} {r}: land {off} off");
                    }
                }
            }
        }
    }

    #[test]
    fn a_part_told_alone_runs_as_the_whole_map_does() {
        let (page, size) = told(|c, r| r > 4 + (c % 3) / 2);
        let whole = run(&page, size, [0, 0, size[0], size[1]], |_, _| true);
        let part = [100, 90, 130, 80];
        let own = run(&page, size, part, |_, _| true);
        for (n, t) in own.iter().enumerate() {
            let [i, j] = [part[0] + n % part[2], part[1] + n / part[2]];
            assert_eq!(*t, whole[j * size[0] + i], "{i} {j}");
        }
        // What the page tells anew changes nothing beyond its reach.
        let mut other = page.clone();
        for j in 140..150 {
            other[j * size[0] + 150..j * size[0] + 160].fill([255, 0, 0, 0]);
        }
        let changed = run(&other, size, [0, 0, size[0], size[1]], |_, _| true);
        for (n, (a, b)) in changed.iter().zip(&whole).enumerate() {
            let [i, j] = [n % size[0], n / size[0]];
            let near =
                (150 - REACH..160 + REACH).contains(&i) && (140 - REACH..150 + REACH).contains(&j);
            assert!(near || a == b, "{i} {j}");
        }
    }

    #[test]
    fn what_is_told_of_unknown_land_moves_nothing() {
        let (page, size) = told(|c, r| r > 4 + (c % 3) / 2);
        let known = |c: i32, r: i32| c < 6 || r < 3;
        let hex = |n: usize| {
            let [x, y] = middle([n % size[0], n / size[0]]);
            geom::tile_at(x, y)
        };
        let whole = [0, 0, size[0], size[1]];
        let lines = [[0; 4], [255; 4], [128, 200, 30, 90]].map(|under| {
            let mut page = page.clone();
            for (n, t) in page.iter_mut().enumerate() {
                let (c, r) = hex(n);
                if !known(c, r) {
                    *t = under;
                }
            }
            run(&page, size, whole, known)
        });
        assert!(lines[0] == lines[1] && lines[0] == lines[2]);
        // A part done alone has the same past the edge, too.
        let part = [150, 60, 90, 120];
        for (n, t) in run(&page, size, part, known).iter().enumerate() {
            let [i, j] = [part[0] + n % part[2], part[1] + n / part[2]];
            assert_eq!(*t, lines[0][j * size[0] + i], "{i} {j}");
        }
    }

    #[test]
    fn a_river_and_its_mouth_stay_where_the_page_has_them() {
        let (mut page, size) = told(|_, r| r > 4);
        for j in 0..size[1] {
            page[j * size[0] + 190..j * size[0] + 200]
                .iter_mut()
                .for_each(|t| t[3] = 90);
        }
        let new = run(&page, size, [0, 0, size[0], size[1]], |_, _| true);
        for j in 0..size[1] {
            assert_eq!(new[j * size[0] + 195], page[j * size[0] + 195]);
        }
    }
}
