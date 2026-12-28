//! Newly seen land comes out of the fog of war softly, nearest the unit that found it first. Each new hex counts as partly
//! unknown for a moment (`late` in ground.wgsl), so the fog's own soft edge draws back over it. This can only show land later
//! than the seat may see it. The board already holds nothing else, and units and works stand clear of the fog throughout.
use super::packets::Known;
use crate::{geom, noise};
use std::collections::BTreeMap;

/// Seconds that one hex takes, and the most that the farthest waits for the nearest.
const EACH: f32 = 0.45;
const APART: f32 = 0.3;
/// Map units the clearing runs in a second.
const SPEED: f32 = 450.;
/// More new land than this in one go is a shared map or another game, not a unit's find.
const MOST: usize = 64;
/// Where a hex's third number holds how much of it is still to clear, over what it has of its own. `LATE` in ground.wgsl.
const LATE: u32 = 9;
/// `EDGE` in ground.wgsl.
const EDGE: u16 = 8;

/// The hexes still to clear, each with when it begins, once a frame has shown it.
#[derive(Default)]
pub struct Unveil(BTreeMap<u32, Option<f32>>);

impl Unveil {
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Whether the next frame differs from the last for this alone.
    pub fn busy(&self) -> bool {
        !self.0.is_empty()
    }

    /// The same seat's land, before and now. Land that it no longer knows is another moment of the game, which shows at once.
    pub fn see(&mut self, before: &[bool], now: &[Option<Known>]) {
        let both = || before.iter().zip(now.iter().map(Option::is_some));
        if both().any(|(&was, is)| was && !is) {
            return self.clear();
        }
        let new: Vec<u32> = (0..)
            .zip(both())
            .filter(|(_, (was, is))| !**was && *is)
            .map(|(tile, _)| tile)
            .collect();
        if new.len() <= MOST && before.contains(&true) {
            self.0.extend(new.into_iter().map(|tile| (tile, None)));
        }
    }

    /// The hexes as a frame at `seconds` shows them, from what they are, or nothing where they are just that. `units` is where
    /// units stand. A stopped clock ends it, and land out of sight is done with at once.
    pub fn frame(
        &mut self,
        hexes: &[[u16; 4]],
        [w, h]: [i32; 2],
        seconds: f32,
        units: impl Iterator<Item = [f32; 2]>,
        sees: impl Fn([f32; 2]) -> bool,
    ) -> Option<Vec<[u16; 4]>> {
        if self.0.is_empty() {
            return None;
        }
        let middle = |tile: u32| geom::center(tile as i32 % w, tile as i32 / w);
        self.0.retain(|&t, _| seconds > 0. && sees(middle(t)));
        // Whoever stands on the new land itself did not find it.
        let off = |[x, y]: [f32; 2], tile: u32| {
            let [a, b] = middle(tile);
            (a - x).hypot(b - y)
        };
        let finders: Vec<_> = units
            .filter(|&at| self.0.keys().all(|&t| off(at, t) > geom::HEX_W / 2.))
            .collect();
        let waits: BTreeMap<u32, f32> = (self.0.iter())
            .filter(|(_, begins)| begins.is_none())
            .map(|(&t, _)| {
                let far = finders.iter().map(|&&at| off(at, t));
                (t, far.fold(f32::MAX, f32::min) / SPEED)
            })
            .collect();
        let first = waits.values().copied().fold(f32::MAX, f32::min);
        for (tile, wait) in waits {
            self.0
                .insert(tile, Some(seconds + (wait - first).min(APART)));
        }
        // Quickly to where the fog begins to thin, then slowly.
        let late = |begins: f32| (1. - (seconds - begins) / EACH).clamp(0., 1.).powi(2);
        self.0
            .retain(|_, begins| begins.is_some_and(|b| late(b) > 0.));
        let mut out = hexes.to_vec();
        for (&tile, begins) in &self.0 {
            let tile = tile as usize;
            let share = begins.map_or(0., late);
            out[tile][2] |= ((share * 127.).ceil() as u16) << LATE;
            // The fog reaches from it into the hexes beside it.
            let beside = (0..6).filter_map(|e| noise::neighbor_index(tile, e, w, h));
            for i in beside.chain([tile]).filter(|&i| hexes[i][0] != 0) {
                out[i][0] |= EDGE;
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legatum_core::types::Terrain;

    const SIZE: [i32; 2] = [8, 5];
    const HEX: [u16; 4] = [2, 1, 271, 0];

    /// Land known as far as this column.
    fn tiles(to: i32) -> Vec<Option<Known>> {
        let tile = |i: i32| (i % SIZE[0] <= to).then_some((Terrain::Plains, true, 0));
        (0..SIZE[0] * SIZE[1]).map(tile).collect()
    }

    fn found(from: i32, to: i32) -> Unveil {
        let mut unveil = Unveil::default();
        unveil.see(
            &tiles(from).iter().map(Option::is_some).collect::<Vec<_>>(),
            &tiles(to),
        );
        unveil
    }

    /// How much of each hex is still to clear at `seconds`.
    fn late(unveil: &mut Unveil, seconds: f32, units: &[[f32; 2]]) -> Option<Vec<u16>> {
        let hexes = vec![HEX; tiles(0).len()];
        let out = unveil.frame(&hexes, SIZE, seconds, units.iter().copied(), |_| true)?;
        assert!(
            out.iter()
                .all(|h| (h[1], h[2] & 511, h[3]) == (HEX[1], HEX[2], HEX[3]))
        );
        Some(out.iter().map(|h| h[2] >> LATE).collect())
    }

    #[test]
    fn it_starts_all_hidden_and_clears_from_the_finder_outward() {
        let mut unveil = found(2, 5);
        let finder = [geom::center(2, 2)];
        let row = |all: &[u16]| all[16..24].to_vec();
        let first = late(&mut unveil, 7., &finder).unwrap();
        assert_eq!(row(&first), [0, 0, 0, 127, 127, 127, 0, 0]);
        let mut last = first;
        for step in 1..14 {
            let now = late(&mut unveil, 7. + step as f32 * 0.05, &finder).unwrap();
            assert!(now.iter().zip(&last).all(|(now, last)| now <= last));
            last = now;
            if step == 3 {
                let row = row(&last);
                assert!(row[3] < row[4] && row[4] < row[5], "{row:?}");
            }
        }
        assert_eq!(late(&mut unveil, 7.85, &finder).unwrap(), [0; 40]);
        assert!(!unveil.busy() && late(&mut unveil, 7.9, &finder).is_none());
    }

    #[test]
    fn only_a_find_in_view_on_a_running_clock_eases() {
        assert!(!found(-1, 3).busy(), "a game that opens");
        assert!(!found(5, 2).busy(), "land forgotten");
        let mut back = found(2, 5);
        back.see(
            &tiles(5).iter().map(Option::is_some).collect::<Vec<_>>(),
            &tiles(1),
        );
        assert!(!back.busy(), "land forgotten on the way");
        let mut still = found(2, 5);
        assert_eq!(late(&mut still, 0., &[]).unwrap(), [0; 40]);
        assert!(!still.busy());
        let mut away = found(2, 5);
        let hexes = [HEX; 40];
        let none = || std::iter::empty();
        let out = away.frame(&hexes, SIZE, 3., none(), |_| false).unwrap();
        assert!(out == hexes && !away.busy());
        // Of two finds the one out of view is done with, also once the view gets there, and holds up no other.
        let mut two = found(2, 5);
        let mut late = |seconds, sees: fn([f32; 2]) -> bool| -> Vec<_> {
            let out = two.frame(&hexes, SIZE, seconds, none(), sees).unwrap();
            out[16..24].iter().map(|h| h[2] >> LATE).collect()
        };
        assert_eq!(late(3., |[x, _]| x > 260.), [0, 0, 0, 0, 0, 127, 0, 0]);
        assert_eq!(late(3.1, |[x, _]| x < 260.), [0; 8]);
        let all = vec![Some((Terrain::Plains, true, 0)); 80];
        let mut shared = Unveil::default();
        shared.see(&[&[true; 10][..], &[false; 70]].concat(), &all);
        assert!(!shared.busy(), "a whole map at once");
    }
}
