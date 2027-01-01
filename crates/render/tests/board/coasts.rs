//! The shore is read from the same field on dry land and at sea.
use super::*;

#[test]
fn unknown_ground_beyond_a_cliff_changes_no_pixel() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let known: Vec<_> = (0..SIZE[0] * SIZE[1]).map(|t| t % SIZE[0] < 8).collect();
    let tiles: Vec<_> = known
        .iter()
        .enumerate()
        .map(|(i, &seen)| {
            let kind = if i / (SIZE[0] as usize) < 5 {
                "Hills"
            } else {
                "Coast"
            };
            seen.then_some((kind, true, 0))
        })
        .collect();
    let land = serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles}).to_string();
    let [a, b] = [[0; 4], [255; 4]].map(|under| {
        let mut board = small_board(&gpu, &land, dry_shores(&known, under));
        see(&gpu, &mut board, [430., 240., 2.4, 45., 0.])
    });
    assert_eq!(
        a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count(),
        0
    );
}

#[test]
fn shallow_water_stays_lighter_than_open_ocean() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let size = shore_size();
    let [shallow, deep] = [("Coast", 170), ("Ocean", 0)].map(|(kind, depth)| {
        let tiles = vec![(kind, true, 0); (SIZE[0] * SIZE[1]) as usize];
        let land =
            serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles}).to_string();
        let mut board = small_board(
            &gpu,
            &land,
            (size, [0, 0, depth, 0].repeat((size[0] * size[1]) as usize)),
        );
        let image = see(&gpu, &mut board, [380., 240., 1.25, 50., 0.]);
        let linear = |x: u8| ((f64::from(x) / 255. + 0.055) / 1.055).powf(2.4);
        let sample = |x, y| {
            let [r, g, b, _] = image.get_pixel(x, y).0;
            116. * (0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)).cbrt() - 16.
        };
        let mut patches = Vec::new();
        for y in (250..650).step_by(20) {
            for x in (350..1090).step_by(20) {
                patches.push((0..81).map(|i| sample(x + i % 9, y + i / 9)).sum::<f64>() / 81.);
            }
        }
        let mean = patches.iter().sum::<f64>() / patches.len() as f64;
        (mean, patches.into_iter().fold(f64::INFINITY, f64::min))
    });
    // The four saved-game views at play zoom had a 19.2 L* gap before the shore change.
    assert!(
        shallow.0 - deep.0 >= 19.2 && shallow.1 > (deep.0 + shallow.0) / 2.,
        "{shallow:?} {deep:?}"
    );
}

/// Wind and waves move the water. A wave must leave a raised cliff face alone.
#[test]
fn surf_stays_below_the_cliff() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(ASHORE);
    let edge = x + 31.;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| {
            (
                if middle(t)[0] < edge {
                    "Hills"
                } else {
                    "Coast"
                },
                true,
                0,
            )
        })
        .collect();
    let packet = serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles});
    let mut board = bare_board(&gpu, &packet.to_string(), coast(edge));
    board
        .set_view([edge, y], 4.8, 90., 0., [360., 225.])
        .unwrap();
    let a = gpu.picture_at(&mut board, [720, 450], 0.);
    let b = gpu.picture_at(&mut board, [720, 450], 4.);
    let mut raised = 0;
    for j in (20..430).step_by(4) {
        for i in 340..365 {
            let Some(([u, v], _)) = board.pick([(i as f32 + 0.5) / 2., (j as f32 + 0.5) / 2.])
            else {
                continue;
            };
            if board.ground(u, v) > 1.5 && (u - edge).abs() < 1.8 {
                raised += 1;
                // One level of rounding at a moving reflection is harmless.
                assert!(
                    a.get_pixel(i, j)
                        .0
                        .iter()
                        .zip(b.get_pixel(i, j).0)
                        .all(|(&x, y)| x.abs_diff(y) < 5),
                    "surf at {u},{v}"
                );
            }
        }
    }
    assert!(raised > 20, "only {raised} samples of cliff");
}

/// A road from the west reaches a harbour, a unit stands along the
/// approach and the next hex holds nets. All remain on their own ground.
#[test]
fn a_coastal_road_unit_harbour_and_nets_keep_their_places() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(ASHORE);
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| {
            (
                if middle(t)[0] < x + 31. {
                    "Hills"
                } else {
                    "Coast"
                },
                true,
                0,
            )
        })
        .collect();
    let packet = serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles});
    let mut board = small_board(&gpu, &packet.to_string(), coast(x + 31.));
    let town = serde_json::json!([0, [[ASHORE, 1, 1, 7, "Celts", 0, 8, 0, [62, 162, 123], 5]]]);
    board.update_cities(&town.to_string()).unwrap();
    let nets = serde_json::json!([0,[{"tile":ASHORE+1,"kind":"FishingBoats","upgraded":false,"pillaged":false}]]);
    board.update_improvements(&nets.to_string()).unwrap();
    let mut roads = vec![0; (SIZE[0] * SIZE[1]) as usize];
    roads[ASHORE as usize] = 8;
    roads[ASHORE as usize - 1] = 1;
    board.update_roads(&roads).unwrap();
    let units = serde_json::json!([0,[{"id":7,"kind":"Spearman","color":[40,90,160,255]}]]);
    board.update_units(&units.to_string()).unwrap();
    gpu.packs(&mut board);
    let at = middle(ASHORE - 1);
    let row = crossing(0, ASHORE - 1, [at[0] - x - 62.353_83 / 2., 0.], 0., [0.; 2]);
    board.pose_units(&row);
    let view = [x, y, 2.4, 90., 0.];
    let road = see(&gpu, &mut board, view);
    assert!(board.towns().contains(&(ASHORE as u32)));
    assert!(board.works().contains(&((ASHORE + 1) as u32)));
    assert_eq!(board.stand(at), at);
    for t in ASHORE - 1..=ASHORE + 1 {
        let [u, v] = middle(t);
        let z = board.ground(u, v);
        assert_eq!(z > -1., t <= ASHORE);
        let p = board.view().unwrap().project([u, v, z]).unwrap();
        assert_eq!(board.pick(p).unwrap().1, t as u32);
    }
    board.update_roads(&vec![0; roads.len()]).unwrap();
    let plain = see(&gpu, &mut board, view);
    let p = board
        .view()
        .unwrap()
        .project([x - 31., y, board.ground(x - 31., y)])
        .unwrap();
    let [u, v] = p.map(|k| (2. * k) as u32);
    let changed = (u - 15..=u + 15)
        .flat_map(|i| (v - 15..=v + 15).map(move |j| (i, j)))
        .filter(|&(i, j)| road.get_pixel(i, j) != plain.get_pixel(i, j))
        .count();
    assert!(changed > 50, "road missing at the approach ({changed})");
}

/// Ocean and tundra must stay on their own sides of the short ice shelf.
/// Compare the bright lip with blue water along a stretch of snowy shore.
#[test]
fn ice_does_not_reach_the_open_water_or_hide_the_snow() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(ASHORE);
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| {
            (
                if middle(t)[0] < x + 31. {
                    "Tundra"
                } else {
                    "Coast"
                },
                true,
                0,
            )
        })
        .collect();
    let packet = serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles});
    let (size, mut field) = coast(x + 31.);
    for t in field.as_chunks_mut::<4>().0 {
        t[3] = 0;
    }
    let mut board = bare_board(&gpu, &packet.to_string(), (size, field));
    let img = see(&gpu, &mut board, [x + 31., y, 2.4, 90., 0.]);
    let mut samples = 0;
    for v in -75..75 {
        let b = y + v as f32;
        // The foot of the bank is where the terrain starts rising from sea level.
        let u = (-40..40)
            .map(|k| x + 31. + k as f32)
            .find(|u| board.ground(*u, b) <= -1.39)
            .expect("water beside the bank");
        let color = |a: f32| {
            let [i, j] = board
                .view()
                .unwrap()
                .project([a, b, board.ground(a, b)])
                .unwrap();
            img.get_pixel((2. * i) as u32, (2. * j) as u32).0
        };
        // Four units back from sea level is the lip. Farther up is mottled heath.
        let snow = color(u - 4.);
        let sea = color(u + 5.);
        assert!(
            (5..=9).any(|k| {
                let water = color(u + k as f32);
                water[2] > water[0]
            }),
            "ice over water at {u},{b}"
        );
        samples += usize::from(snow[0] > sea[0] && sea[2] > sea[0]);
    }
    eprintln!("{samples} clear snow and water pairs of 150");
    assert!(samples >= 136, "only {samples} clear snow and water pairs");
}

/// Film the same short, straight shore. The land stays in sight even
/// when the player only remembers the sea. The river runs east to the sea.
fn tide<const N: usize>(
    gpu: &Gpu,
    rocky: bool,
    seen: bool,
    river: bool,
    times: [f32; N],
) -> [image::RgbaImage; N] {
    let [x, y] = middle(ASHORE);
    let edge = x + 31.176_915;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| {
            if middle(t)[0] < edge {
                (if rocky { "Hills" } else { "Desert" }, true, 0)
            } else {
                ("Coast", seen, 0)
            }
        })
        .collect();
    let packet = serde_json::json!({"format":FORMAT,"seat":0,"size":SIZE,"tiles":tiles});
    let (size, mut field) = coast(edge);
    if river {
        for (i, t) in field.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let b = 2. * (i as u32 / size[0]) as f32 + 1. - 36.;
            t[1] = (128. + 16. * (1.25 - (b - y).abs())).clamp(0., 255.) as u8;
        }
    }
    let mut board = bare_board(gpu, &packet.to_string(), (size, field));
    board
        .set_view([edge, y], 4.8, 90., 0., [360., 225.])
        .unwrap();
    times.map(|time| gpu.picture_at(&mut board, [720, 450], time))
}

#[test]
fn the_breaker_moves_off_sand_and_runs_up_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // Eight moments in one wave (OFTEN in water.wgsl). On the shaded
    // bank even the brightest wash is grey, so measure its change in blue.
    let times: [f32; 8] = std::array::from_fn(|i| i as f32 / (8. * 0.105));
    let frames = tide(&gpu, false, true, false, times);
    // The shore is at column 360. There are 9.6 pixels per map unit.
    for band in [338..354, 380..430] {
        let moving = band
            .clone()
            .flat_map(|x| (100..350).map(move |y| (x, y)))
            .filter(|&(x, y)| {
                let blue = frames.iter().map(|f| f.get_pixel(x, y)[2]);
                let high = blue.clone().max().unwrap();
                high - blue.min().unwrap() > 30 && (x < 360 || high > 165)
            })
            .count();
        assert!(moving > 20, "only {moving} moving foam pixels in {band:?}");
    }
}

#[test]
fn remembered_water_beside_visible_sand_is_quiet() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [a, b] = tide(&gpu, false, false, false, [0., 4.]);
    let [visible] = tide(&gpu, false, true, false, [0.]);
    let mut dimmed = 0;
    for x in 366..430 {
        for y in 130..320 {
            let p = a.get_pixel(x, y);
            assert_eq!(p, b.get_pixel(x, y), "motion at {x},{y}");
            let bright = visible.get_pixel(x, y);
            dimmed += usize::from(bright[0] > 185 && bright[0] > p[0].saturating_add(10));
        }
    }
    assert!(dimmed > 20, "only {dimmed} dimmed pixels");
}

#[test]
fn no_breaker_crosses_a_river_mouth_on_rock_or_sand() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for rocky in [true, false] {
        let [a, b] = tide(&gpu, rocky, true, true, [0., 4.]);
        // Reflections move, but no bright crest passes over the river tongue.
        for x in 364..425 {
            for y in 218..232 {
                let (p, q) = (a.get_pixel(x, y), b.get_pixel(x, y));
                assert!(
                    p[0].abs_diff(q[0]) < 40 || p[0].max(q[0]) < 185,
                    "foam (rocky={rocky}) at {x},{y}: {p:?} {q:?}"
                );
            }
        }
    }
}
