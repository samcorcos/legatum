//! The wind in what grows: how far each tree, hedge and tuft gives way (wind.wgsl moves it). One wind blows over the whole
//! board, the way the sea's swell runs.
use super::relief::smooth;

/// How far the top of a plant goes in the strongest gust, as a share of its height.
pub const TREE: f32 = 0.14;
/// A fir's dark, narrow crown flickers more for the same bend, so it bends less.
const FIR: f32 = 0.09;
pub const HEDGE: f32 = 0.05;
pub const GRASS: f32 = 0.26;

/// How far one of [`super::scatter::MODELS`] goes.
pub fn tree(model: u8) -> f32 {
    let name = super::scatter::MODELS[usize::from(model)];
    let fir = name.starts_with("fir") || name == "spruce";
    if fir { FIR } else { TREE }
}

/// Frames a second it asks of the page's slow clock: the water's own.
pub const RATE: u8 = 8;

/// Device pixels to a map unit below which no gust shows on the crops (`in_the_wind` in crops.wgsl).
pub const CROPS: f32 = 0.65;

/// The most device pixels a plant's top may go.
const MOST: f32 = 7.;

/// `Stand::blend` of a plant `high` map units high where a map unit is so many device pixels: how far its top goes in
/// 64ths of a map unit, then its height in eighths. Nothing where the player could not see it move, and close up no further than
/// `MOST`, or the slow clock would show its steps.
pub fn give(share: f32, high: f32, pixels: f32) -> [u8; 4] {
    let far = share * high;
    let far = (far * smooth(0.4, 1., far * pixels)).min(MOST / pixels);
    let byte = |v: f32| v.round().clamp(0., 255.) as u8;
    [byte(64. * far), byte(8. * high).max(1), 0, 0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crops_ask_for_frames_as_far_off_as_they_show_the_gust() {
        let shader = include_str!("crops.wgsl");
        assert!(shader.contains("smoothstep(.65,1.1,zoom)") && CROPS == 0.65);
    }

    #[test]
    fn a_plant_bends_by_its_height_and_stands_still_far_off() {
        let [far, high, ..] = give(TREE, 12., 2.5);
        assert_eq!((far, high), (108, 96));
        assert!(give(GRASS, 2.5, 5.)[0] > 40);
        assert_eq!(give(TREE, 12., 0.2)[0], 0);
        // Close up it goes no further in pixels.
        assert_eq!(give(TREE, 12., 7.)[0], 64);
        assert_eq!([0, 3, 4, 5].map(tree), [TREE, TREE, FIR, FIR]);
        // The tallest tree there is still fits.
        assert!(give(TREE, 25., 1.8).iter().all(|&b| b < 255));
    }
}
