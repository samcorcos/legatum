//! Town ground follows the existing frontages. It never relocates a building.
use super::*;
use crate::board::{towns, works};

impl Plan {
    /// Medieval ground. Each texel keeps distance to the yard, how many stones
    /// remain, distance to Walls and signed distance to the paving edge.
    pub fn cobbles(&self, lots: &[Lot], site: &Site) -> Vec<[u8; 4]> {
        let middle = square(site.tile);
        let roads = if site.roads == 0 && self.walls.is_some() {
            1 << towns::FRONT
        } else {
            site.roads
        };
        let ways: Vec<_> = (0..6)
            .filter(|e| roads >> e & 1 != 0)
            .map(|e| {
                let [gate, knee, centre] = road(middle, e);
                [gate.map(|x| 2. * x), knee, centre]
            })
            .collect();
        let road_off = |at| {
            ways.iter()
                .map(|w| from_way(at, w))
                .fold(f32::MAX, f32::min)
        };
        let green: Vec<_> = self
            .places
            .iter()
            .filter(|p| {
                matches!(
                    lots[p.lot].model.as_str(),
                    "village-less-00" | "village-less-05" | "town-07" | "town-09"
                )
            })
            .collect();
        let [centre, axis] = [self.lanes[0][0], self.lanes[0][1]];
        let [dx, dy] = [axis[0] - centre[0], axis[1] - centre[1]];
        let size = dx.hypot(dy);
        let plaza = |[x, y]: [f32; 2]| {
            let [x, y] = [x - centre[0], y - centre[1]];
            let (a, b) = ((dx * x + dy * y) / size, (dx * y - dy * x) / size);
            (a.abs() - 5.4 - size * 0.42)
                .max(-b - 4.9)
                .max(b - 7.4)
                .max(0.8 * a + 0.6 * b - 6.2)
                .max(-0.65 * a - 0.76 * b - 6.)
        };
        let houses: Vec<_> = self.places.iter().filter(|p| lots[p.lot].house).collect();
        let door = |p: &Place| p.over([0., p.half[1]], 1.);
        // Only pave a side lane between real destinations. The lane from the
        // market to the road can meet a row of houses. The paving then stops
        // on both sides of the row.
        let mut streets: Vec<&[[f32; 2]]> = vec![&self.lanes[1]];
        if roads != 0 {
            streets.push(&self.lanes[2]);
        }
        let mut paths = Vec::new();
        for way in &self.lanes[3..] {
            let joined = |at| {
                plaza(at) < 0.6
                    || road_off(at) < 2.1
                    || streets.iter().any(|w| from_way(at, w) < 1.45)
            };
            let serves = |at: [f32; 2]| {
                houses.iter().any(|p| {
                    let [x, y] = door(p);
                    (at[0] - x).hypot(at[1] - y) < 1.65
                })
            };
            let [a, b] = [way[0], way[1]];
            let inner = |q: [f32; 2]| q[0].hypot(q[1]) < site.room.reach * 0.60;
            if inner(a)
                && inner(b)
                && ((joined(a) && (joined(b) || serves(b))) || (joined(b) && serves(a)))
            {
                streets.push(way);
            } else {
                paths.push(way);
            }
        }
        let lane = |at| {
            streets
                .iter()
                .map(|w| from_way(at, w) - 1.16)
                .fold(plaza(at), f32::min)
        };
        works::map(works::TOWN, |at| {
            let wall = self.walls.as_ref().map_or(f32::MAX, |w| w.outside(at));
            let out = if self.walls.is_some() {
                wall
            } else {
                at[0].hypot(at[1]) - site.room.reach * 0.70
            };
            let main = road_off(at);
            let verge = if self.walls.is_none() {
                smooth(-8., 0., out)
            } else {
                0.
            };
            let street = (main - 2.05 + 0.15 * verge).max(out);
            let paving = street.min(if self.walls.is_some() {
                lane(at).max(wall)
            } else {
                lane(at)
            });
            let garden = green
                .iter()
                .map(|p| p.distance(at))
                .fold(f32::MAX, f32::min);
            // Stop at the bank, at closed sides and at actual building footprints.
            // Outside the hex only the reserved road corridor may cross fields.
            let house = self.houses(at);
            let across = at[0].abs().max(0.5 * at[0].abs() + 0.8660254 * at[1].abs());
            let bank = BANK - site.room.open(at);
            let field = (across - HEX_W * 0.5 + 0.8).min(main - 2.05);
            let paving = paving.max(bank).max(field).max(0.48 - 1.8 * house);
            let yard = (house - 0.8).min(wall - 0.4).max(3.9 - 2.5 * garden);
            let path = paths
                .iter()
                .map(|w| from_way(at, w))
                .fold(f32::MAX, f32::min);
            let far = yard.min(path - 1.6).min(paving - 0.55 + 3. * verge);
            let tone = if main < 4.8 && verge > 0. {
                96. * (1. - verge)
            } else {
                154.
            };
            [far, tone, wall.abs() * 25., 128. - 48. * paving]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::pack;

    #[test]
    fn market_stays_put_and_streets_stop_at_the_bank_and_buildings() {
        let age = towns::MEDIEVAL;
        let name = towns::look(age, 1);
        let pack = Pack::read(&pack::files(&towns::pack(name))).unwrap();
        let lots = lots(&pack).unwrap();
        let mut markets = 0;
        // Every population in a tier uses the same plan and reach.
        for n in 1..=13 {
            let first = towns::SIZES[towns::size(n)];
            for walls in [false, true] {
                assert_eq!(towns::reach(age, n, walls), towns::reach(age, first, walls));
            }
        }
        for i in 0..12 {
            let tile = [0, 9, 23, 332][i % 4];
            let coast = if i == 0 { f32::MAX } else { 23. + i as f32 };
            let (sin, cos) = (i as f32 * FRAC_PI_3).sin_cos();
            let dry = |[x, y]: [f32; 2]| coast - x * cos - y * sin;
            let shut = [0, 1, 6, 40][i % 4];
            let mut market = None;
            for (tier, people) in towns::SIZES.into_iter().enumerate() {
                for walls in [false, true] {
                    for roads in [0, 1, 9, 21] {
                        let site = Site {
                            tile,
                            roads,
                            scale: scale(&lots, towns::houses(name)),
                            walls: walls.then(|| towns::walls(name)),
                            room: Room {
                                reach: towns::reach(age, people, walls),
                                shut,
                                dry: &dry,
                            },
                        };
                        let town = medieval::plan(&lots, &site, tier);
                        let centre = town.lanes[0][0];
                        assert_eq!(*market.get_or_insert(centre), centre);
                        // The first two lanes link chapel, market and road.
                        // Each later path joins the network already laid out.
                        assert_eq!(town.lanes[1][1], centre);
                        assert_eq!(town.lanes[2], [centre, square(tile)]);
                        for (index, way) in town.lanes.iter().enumerate().skip(3) {
                            assert!(way.iter().any(|&p| {
                                town.lanes[1..index].iter().any(|w| from_way(p, w) <= 0.11)
                            }));
                        }
                        let map = town.cobbles(&lots, &site);
                        let side = works::YARD as usize;
                        let pos = |n: usize| ((n as f32 + 0.5) / side as f32 - 0.5) * works::TOWN;
                        let mut room = 0;
                        for (k, sample) in map.iter().enumerate() {
                            let at = [pos(k % side), pos(k / side)];
                            let paved = sample[3] > 128;
                            let near = (at[0] - centre[0]).hypot(at[1] - centre[1]) < 3.;
                            if !near && !paved {
                                continue;
                            }
                            let free = site.room.open(at) > BANK
                                && town.houses(at) > 0.3
                                && town.walls.as_ref().is_none_or(|w| w.outside(at) < 0.);
                            if near && free {
                                room += 1;
                                assert!(paved);
                            }
                            if paved {
                                assert!(site.room.open(at) > BANK);
                                assert!(town.houses(at) > 0.);
                                assert!(town.walls.as_ref().is_none_or(|w| w.outside(at) < 0.));
                                let hex =
                                    at[0].abs().max(0.5 * at[0].abs() + 0.8660254 * at[1].abs());
                                if hex > HEX_W * 0.5 {
                                    let gates = if walls && roads == 0 {
                                        1 << towns::FRONT
                                    } else {
                                        roads
                                    };
                                    assert!((0..6).any(|e| gates >> e & 1 != 0
                                        && from_line(at, [0.; 2], gate(e).map(|x| 2. * x)) < 2.1));
                                }
                            }
                        }
                        markets += usize::from(room > 0);
                    }
                }
            }
        }
        assert!(markets > 300, "{markets} markets");
    }
}
