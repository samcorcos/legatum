//! The scanned rock of a high range, as the land's shape has it. Its picture comes in a pack (`assets/tabletop/cliff`), and
//! `scanned` in crag.wgsl paints it on. `tools/art/tabletop/cliff.py` makes both from one scan.

/// The pack with its picture.
pub const PACK: &str = "cliff";
/// The side of that picture, in texels.
pub const PAINT: u32 = 512;
/// How much of the map the scan covers: `CLIFF` in crag.wgsl.
const SIZE: f32 = 90.;
const SIDE: usize = 128;
static OUT: &[u8; SIDE * SIDE] = texels(include_bytes!("cliff.u8"));

/// The heights in a file that begins with `RISE`, then how many there are across and down. Any other file fails the build.
const fn texels(file: &[u8]) -> &[u8; SIDE * SIDE] {
    let Some((&[b'R', b'I', b'S', b'E', a, b, c, d, e, f, g, h], heights)) =
        file.split_first_chunk::<12>()
    else {
        panic!("cliff.u8 does not begin with RISE and its size");
    };
    let [across, down] = [[a, b, c, d], [e, f, g, h]];
    assert!(
        u32::from_le_bytes(across) as usize == SIDE && u32::from_le_bytes(down) as usize == SIDE,
        "cliff.u8 has another size"
    );
    assert!(
        heights.len() == SIDE * SIDE,
        "cliff.u8 is cut short or too long"
    );
    heights.first_chunk().unwrap()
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
}
