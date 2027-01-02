//! The scanned rock of a high range, as the land's shape has it. Its picture comes in a pack (`assets/tabletop/cliff`), and
//! `scanned` in crag.wgsl paints it on. `tools/art/tabletop/cliff.py` makes both from one scan.

/// The pack with its picture.
pub const PACK: &str = "cliff";
/// The side of that picture, in texels.
pub const PAINT: u32 = 512;
/// How much of the map the scan covers: `CLIFF` in crag.wgsl.
const SIZE: f32 = 90.;
const SIDE: usize = 128;
pub const LEDGE: usize = 256;
static OUT: &[u8; SIDE * SIDE] = texels::<SIDE, { SIDE * SIDE }>(include_bytes!("cliff.u8"));

/// The heights in a file that begins with `RISE`, then how many there are across and down. Any other file fails the build.
const fn texels<const N: usize, const COUNT: usize>(file: &[u8]) -> &[u8; COUNT] {
    let Some((&[b'R', b'I', b'S', b'E', a, b, c, d, e, f, g, h], heights)) =
        file.split_first_chunk::<12>()
    else {
        panic!("height scan does not begin with RISE and its size");
    };
    let [across, down] = [[a, b, c, d], [e, f, g, h]];
    assert!(
        u32::from_le_bytes(across) as usize == N && u32::from_le_bytes(down) as usize == N,
        "height scan has another size"
    );
    assert!(
        heights.len() == COUNT && COUNT == N * N,
        "height scan is cut short or too long"
    );
    heights.first_chunk().unwrap()
}

/// Hills need the same stone before and after the optional high range picture
/// arrives. Derive its slopes, height and local contrast from the built-in scan.
pub fn ledges() -> Vec<[u8; 4]> {
    // A tile cut at full density by tools/art/tabletop/hill_stone.py.
    static HEIGHTS: &[u8; LEDGE * LEDGE] =
        texels::<LEDGE, { LEDGE * LEDGE }>(include_bytes!("ledges.u8"));
    let mut paint = Vec::with_capacity(LEDGE * LEDGE);
    for y in 0..LEDGE {
        for x in 0..LEDGE {
            let at = |i: usize, j: usize| i32::from(HEIGHTS[(j % LEDGE) * LEDGE + i % LEDGE]);
            let z = at(x, y);
            let dx = at(x + 1, y) - at(x + LEDGE - 1, y);
            let dy = at(x, y + LEDGE - 1) - at(x, y + 1);
            let around = at(x + 3, y) + at(x + LEDGE - 3, y) + at(x, y + 3) + at(x, y + LEDGE - 3);
            let signed = |v: i32| (128 + v).clamp(0, 255) as u8;
            paint.push([
                signed(3 * dx / 2),
                signed(3 * dy / 2),
                z as u8,
                signed(z - around / 4),
            ]);
        }
    }
    paint
}

/// How far the stone stands out at a place on the scan, from 0 to 1.
fn at(x: f32, y: f32) -> f32 {
    let [x, y] = [x, y].map(|v| v / SIZE * SIDE as f32 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (u, v) = (x - i, y - j);
    let texel = |a: f32, b: f32| {
        let on = |v: f32| v as i32 as usize % SIDE;
        f32::from(OUT[on(j + b) * SIDE + on(i + a)]) / 255.
    };
    let row = |b: f32| texel(0., b) + (texel(1., b) - texel(0., b)) * u;
    row(0.) + (row(1.) - row(0.)) * v
}

/// How far the stone stands out on a mountainside `high` up that falls off by `slope`. The scan lies on it from two sides, as
/// the paint has it.
pub fn out([x, y]: [f32; 2], high: f32, slope: [f32; 2]) -> f32 {
    let [a, b] = slope.map(|v| v.powi(4));
    let up = 1.2 * high;
    (a * at(y + 0.37 * x, -up - 0.21 * x) + b * at(x + 0.43 * y + 23., -up + 0.17 * y))
        / (a + b).max(1e-4)
}

/// Break the crest at joints in the same scan that shapes the ranges. The
/// seaward slope spans several mesh samples. A high step in one interval
/// makes alternate triangles stick out of the water when seen from the side.
pub fn shore(x: f32, y: f32, inland: f32) -> f32 {
    use super::relief::{smooth, swell};
    let (u, v) = (0.83 * x + 0.56 * y, 0.83 * y - 0.56 * x);
    let fold = swell(u / 16., v / 13., 91);
    let seam = swell(x / 5.5, y / 6.5, 92);
    let stone = at(1.2 * u, 1.2 * v);
    let cut = at(-1.83 * v + 29., 1.83 * u);
    let ledge = inland + 3.4 * fold + 1.8 * seam + 2.2 * (stone - 0.5);
    // Coves lower the upper wall into stepped ledges instead of cutting a vertical slot.
    let head = 0.28 + 0.72 * smooth(-0.34, 0.14, fold + 0.35 * seam);
    let joint = smooth(0.18, 0.54, cut);
    let tier = smooth(0.6, 2.8, ledge) * (2.6 + 3.6 * stone + 1.1 * seam) * (0.36 + 0.64 * joint);
    let bench = smooth(-1.9, 0.1, ledge) * (1.2 + 2.1 * cut) * (0.55 + 0.45 * stone);
    let stack = smooth(0.10, 0.38, seam + 0.55 * fold) * (2.2 + 2.4 * cut);
    let foot = (inland + 2.5).max(0.);
    let apron = smooth(-2.5, 1.4, inland) * (1. - smooth(3.4, 8.5, inland));
    (apron * (head * tier).max(bench).max(stack)).min(foot * 0.55 + 0.22 * foot * foot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scan_goes_on_into_itself_and_lies_as_the_paint_has_it() {
        for k in 0..400 {
            let (x, y) = (k as f32 * 1.7 - 300., k as f32 * 0.9 - 200.);
            assert!((0. ..=1.).contains(&at(x, y)));
            assert!((at(x, y) - at(x + SIZE, y - SIZE)).abs() < 0.01, "{x} {y}");
            // No step anywhere, also not from one side of it to the other.
            assert!((at(x, y) - at(x + 0.1, y + 0.1)).abs() < 0.05, "{x} {y}");
        }
        let paint = include_str!("crag.wgsl");
        for line in [
            "const CLIFF = 90.;",
            "vec2(p.y+.37*p.x,-1.2*high-.21*p.x)",
            "vec2(p.x+.43*p.y+23.,-1.2*high+.17*p.y)",
        ] {
            assert!(paint.contains(line), "{line}");
        }
    }

    #[test]
    fn the_rock_stays_in_the_shore_strip_and_rises_gradually_at_the_water() {
        let mut tallest = 0_f32;
        for i in 0..500 {
            let x = i as f32 * 0.7;
            let y = 110. + x * 0.37;
            for d in [-12., -2.5, 8.5, 16.] {
                assert_eq!(shore(x, y, d), 0.);
            }
            for d in [-2., -1.5, -1., -0.5, 0.] {
                assert!(shore(x, y, d) <= 1.11 * (d + 2.5));
            }
            tallest = tallest.max(shore(x, y, 3.));
        }
        assert!((4.0..7.5).contains(&tallest));
    }
}
