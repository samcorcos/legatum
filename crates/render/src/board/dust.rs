//! The puff of dust that hides the place of something just built while it takes its place (settling.rs).
//!
//! It bursts out of the ground, hides the place, and thins as the wind takes it. Where each part of it is follows from its age
//! alone. The spray of a waterfall draws it (spray.rs).
use super::relief::smooth;
use super::spray::Puff;
use crate::noise::rnd;
use std::f32::consts::TAU;

/// Dust over one thing that was built: a town, a land work or a wonder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cloud {
    /// The middle of its foot.
    pub at: [f32; 3],
    /// How far out the thing goes, and how high.
    pub wide: f32,
    pub high: f32,
    /// How much of its time is over, from 0 to 1.
    pub age: f32,
    /// What tells its shape from the others'.
    pub own: u32,
}

/// Its parts are all there from the first of these ages, and begin to go at the second.
const FULL: [f32; 2] = [0.09, 0.3];
/// How far the wind has taken it by its end, the way the sea's swell runs.
const BLOWN: [f32; 2] = [4.2, -1.1];

impl Cloud {
    /// How many parts it has. A wonder needs more than a farmhouse.
    fn count(&self) -> usize {
        (6. + self.wide * (self.wide + self.high) / 27.).min(48.) as usize
    }

    pub fn puffs(&self) -> impl Iterator<Item = Puff> + use<> {
        let (own, age, n) = (*self, self.age, self.count());
        let part = (0.5 * own.wide).max(0.3 * own.high).clamp(4.2, 13.);
        // It bursts out, and then hardly spreads any more.
        let out = 1. - (1. - age).powi(8);
        // From the rim inwards: drawn last, the high middle lies over the dark feet of the rest.
        (0..n).rev().map(move |k| {
            let luck = |what| rnd(i64::from(own.own) * 64 + k as i64, what, 9041) as f32;
            let far = ((k as f32 + 0.5) / n as f32).sqrt();
            let (sin, cos) = (2.4 * k as f32 + TAU * luck(0) / n as f32).sin_cos();
            let reach = own.wide * far * (0.5 + 0.55 * out);
            // Low at its rim, and as high as the thing over its middle.
            let up = (0.618 * k as f32 + luck(1)).fract() * (1. - 0.6 * far * far);
            let blown = age * age;
            Puff {
                at: [
                    own.at[0] + cos * reach + BLOWN[0] * blown,
                    own.at[1] + sin * reach + BLOWN[1] * blown,
                    own.at[2] + 0.3 * part + own.high * up * (0.4 + 0.6 * out) + 2. * blown,
                ],
                wide: part * (0.55 + 0.6 * out + 0.25 * age) * (0.85 + 0.3 * luck(2)),
                shown: smooth(0., FULL[0], age) * (1. - smooth(FULL[1], 1., age)),
                own: luck(3),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dust_comes_from_nothing_hides_the_whole_place_and_goes() {
        for (wide, high) in [(3., 4.), (14., 9.), (26., 44.)] {
            let at = |age| -> Vec<Puff> {
                let cloud = Cloud {
                    at: [0.; 3],
                    wide,
                    high,
                    age,
                    own: 7,
                };
                cloud.puffs().collect()
            };
            assert!(
                [0., 1.]
                    .iter()
                    .all(|&a| at(a).iter().all(|p| p.shown == 0.))
            );
            let thick = at(0.11);
            assert!(thick.iter().all(|p| p.shown == 1.));
            // As wide and as high as what it hides.
            let most = |f: &dyn Fn(&Puff) -> f32| thick.iter().map(f).fold(0., f32::max);
            assert!(most(&|p| p.at[0].hypot(p.at[1]) + p.wide) > wide);
            assert!(most(&|p| p.at[2] + p.wide) > 0.8 * high, "{wide} {high}");
            // Nothing in it jumps from frame to frame.
            for step in 0..72 {
                let [a, b] = [step, step + 1].map(|s| at(s as f32 / 72.));
                for (p, q) in a.iter().zip(&b) {
                    let far = glam::Vec3::from(p.at).distance(q.at.into());
                    assert!(far < 0.08 * (wide + high) + 0.3, "{p:?} {q:?}");
                }
            }
        }
    }
}
