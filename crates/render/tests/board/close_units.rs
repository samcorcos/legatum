//! Units seen from close by (`board/close_units.rs`), with a finer copy that the test makes from the unit's own pack: more and
//! smaller triangles on the very same shape.
use super::*;
use legatum_render::board::pack::{Corner, Hold};
use std::collections::BTreeSet;

type Files = BTreeMap<String, Vec<u8>>;
const CLOSE: &str = "unit-foot-close";
/// Somewhere with room round it.
const HOME: i32 = 4 * SIZE[0] + 5;

fn light() -> (PathBuf, Files) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop/unit-foot");
    let files = std::fs::read_dir(&folder).unwrap().map(|e| {
        let e = e.unwrap();
        let name = e.file_name().into_string().unwrap();
        (name, std::fs::read(e.path()).unwrap())
    });
    (folder.clone(), files.collect())
}

/// The corner halfway along a side, unless it would hang on more than four bones.
fn halfway([a, b]: [&(Corner, Hold); 2]) -> Option<(Corner, Hold)> {
    let mut shares: BTreeMap<u8, u32> = BTreeMap::new();
    for h in [a.1, b.1] {
        for (bone, share) in h.bones.iter().zip(h.shares).filter(|h| h.1 > 0) {
            *shares.entry(*bone).or_default() += u32::from(share);
        }
    }
    let mut hold = Hold {
        bones: [0; 4],
        shares: [0; 4],
    };
    if shares.len() > 4 {
        return None;
    }
    for (k, (bone, share)) in shares.into_iter().enumerate() {
        (hold.bones[k], hold.shares[k]) = (bone, (share / 2) as u8);
    }
    let rest = 255 - hold.shares.iter().map(|&s| u32::from(s)).sum::<u32>();
    let most = (0..4).max_by_key(|&k| hold.shares[k]).unwrap();
    hold.shares[most] += rest as u8;
    let (a, b) = (&a.0, &b.0);
    let sum: [f32; 3] = std::array::from_fn(|k| f32::from(a.normal[k]) + f32::from(b.normal[k]));
    let long = sum.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.);
    let normal = std::array::from_fn(|k| match k {
        3 => ((i16::from(a.normal[3]) + i16::from(b.normal[3])) / 2) as i8,
        _ => (sum[k] / long * 127.).round() as i8,
    });
    let corner = Corner {
        position: std::array::from_fn(|k| (a.position[k] + b.position[k]) / 2.),
        normal,
        uv: std::array::from_fn(|k| ((u32::from(a.uv[k]) + u32::from(b.uv[k])) / 2) as u16),
        extra: std::array::from_fn(|k| ((u32::from(a.extra[k]) + u32::from(b.extra[k])) / 2) as u8),
    };
    Some((corner, hold))
}

/// Halve the longest sides again and again until there are so many triangles.
fn refine(corners: &mut Vec<(Corner, Hold)>, sides: &mut Vec<[u16; 3]>, triangles: usize) {
    let mut limit = 8.;
    while sides.len() < triangles {
        let mut halves: BTreeMap<[u16; 2], Option<u16>> = BTreeMap::new();
        let mut more = vec![];
        for &[a, b, c] in sides.iter() {
            let mut half = |a: u16, b: u16| {
                *halves.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                    let ends = [a, b].map(|k| corners[usize::from(k)]);
                    let [p, q] = ends.map(|e| e.0.position);
                    let long = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
                    let new = (long > limit).then(|| halfway([&ends[0], &ends[1]]))??;
                    corners.push(new);
                    u16::try_from(corners.len() - 1).ok()
                })
            };
            let [ab, bc, ca] = [half(a, b), half(b, c), half(c, a)];
            match [ab, bc, ca] {
                [None, None, None] => more.push([a, b, c]),
                [Some(m), None, None] => more.extend([[a, m, c], [m, b, c]]),
                [None, Some(m), None] => more.extend([[b, m, a], [m, c, a]]),
                [None, None, Some(m)] => more.extend([[c, m, b], [m, a, b]]),
                [Some(m), Some(n), None] => more.extend([[m, b, n], [a, m, n], [a, n, c]]),
                [None, Some(m), Some(n)] => more.extend([[m, c, n], [b, m, n], [b, n, a]]),
                [Some(n), None, Some(m)] => more.extend([[m, a, n], [c, m, n], [c, n, b]]),
                [Some(m), Some(n), Some(o)] => {
                    more.extend([[a, m, o], [m, b, n], [o, n, c], [m, n, o]]);
                }
            }
        }
        *sides = more;
        limit *= 0.8;
    }
}

/// A finer copy of the Spearman, its levels at least so fine.
fn finer(triangles: [usize; 2], paint: [u32; 2]) -> Files {
    let (_, mut files) = light();
    let mut list: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    let nearest = list["models"]["foot"]["levels"][0].clone();
    let part = |what: &str| {
        let range = [0, 1].map(|k| nearest[what][k].as_u64().unwrap() as usize);
        range[0]..range[0] + range[1]
    };
    let corners: Vec<Corner> = bytemuck::pod_collect_to_vec(&files["mesh.v"]);
    let holds: Vec<Hold> = bytemuck::pod_collect_to_vec(&files["skin.v"]);
    let indices: Vec<u16> = bytemuck::pod_collect_to_vec(&files["mesh.i"]);
    let own: Vec<_> = corners.into_iter().zip(holds).collect();
    let (mut mesh, mut skin, mut order) = (vec![], vec![], Vec::<u16>::new());
    let levels = triangles.map(|least| {
        let mut corners = own[part("corners")].to_vec();
        let mut sides = indices[part("indices")].as_chunks::<3>().0.to_vec();
        refine(&mut corners, &mut sides, least);
        let first = [mesh.len(), order.len()];
        mesh.extend(corners.iter().map(|c| c.0));
        skin.extend(corners.iter().map(|c| c.1));
        order.extend(sides.as_flattened());
        serde_json::json!({"corners": [first[0], corners.len()], "indices": [first[1], 3 * sides.len()]})
    });
    list["models"]["foot"]["levels"] = levels.to_vec().into();
    list["paint"]["size"] = paint.to_vec().into();
    list["poses_of"] = "unit-foot".into();
    for key in ["poses", "clips", "gait", "base"] {
        list.as_object_mut().unwrap().remove(key);
    }
    files.remove("poses.f32");
    files.insert("mesh.v".into(), bytemuck::cast_slice(&mesh).to_vec());
    files.insert("skin.v".into(), bytemuck::cast_slice(&skin).to_vec());
    files.insert("mesh.i".into(), bytemuck::cast_slice(&order).to_vec());
    files.insert("manifest.json".into(), list.to_string().into_bytes());
    files
}

fn come(gpu: &Gpu, board: &mut Board, files: &Files, paint: bool) -> Result<(), String> {
    let (d, q) = (&gpu.device, &gpu.queue);
    board.install_pack(d, q, CLOSE, files, &|file, [w, h], to| {
        let picture = image::open(light().0.join(file)).map_err(|e| e.to_string())?;
        let picture = picture.resize_exact(w, h, image::imageops::FilterType::Triangle);
        gpu.send(to, &picture.to_rgba8());
        paint.then_some(()).ok_or("no picture".into())
    })
}

/// Open land with a Spearman on each of these hexes.
fn country(gpu: &Gpu, homes: &[i32], live: impl Fn(i32) -> bool) -> Board {
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| ("Plains", live(i), 0))
        .collect();
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    let mut board = small_board(gpu, &land.to_string(), shore);
    let units: Vec<_> = (0..homes.len())
        .map(|k| serde_json::json!({"id": k + 1, "kind": "Spearman", "faction": null, "raider": false, "color": [20, 80, 100, 255]}))
        .collect();
    board
        .update_units(&serde_json::json!([0, units]).to_string())
        .unwrap();
    gpu.packs(&mut board);
    board.offer_close("foot", true);
    stand(&mut board, homes, 0., 0., 0.);
    board
}

fn stand(board: &mut Board, homes: &[i32], clip: f32, share: f32, turn: f32) -> usize {
    let rows = homes.iter().enumerate().flat_map(|(k, &home)| {
        let [x, y] = middle(home);
        let unit = k as f32;
        [
            unit,
            home as f32,
            x,
            y,
            turn,
            1.,
            clip,
            share,
            1.,
            0.,
            0.,
            x,
            y,
            x,
            y,
            0.,
            0.,
        ]
    });
    board.pose_units(&rows.collect::<Vec<_>>()).len()
}

/// Two device pixels to a point, on a view that looks at the Spearman.
fn look(gpu: &Gpu, board: &mut Board, zoom: f32, seconds: f32) -> image::RgbaImage {
    let [x, y] = middle(HOME);
    board
        .set_view([x, y - 14.], zoom, 50., 0., [300., 260.])
        .unwrap();
    gpu.picture_at(board, [600, 520], seconds)
}

/// The pixels that differ clearly.
fn apart(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    let far =
        |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..3).any(|k| a[k].abs_diff(b[k]) > 24);
    a.pixels().zip(b.pixels()).filter(far).count()
}

#[test]
fn a_unit_asks_for_its_finer_copy_only_from_close_by() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let asks = |board: &mut Board, zoom: f32| {
        look(&gpu, board, zoom, 0.);
        board.packs_close()
    };
    assert!(board.packs_close().is_empty(), "before a picture");
    assert!(!board.packs_wanted().iter().any(|n| n == CLOSE));
    assert!(asks(&mut board, 1.25).is_empty(), "at play zoom");
    // On the way in, before it would show.
    assert_eq!(asks(&mut board, 1.8), [CLOSE]);
    let few = board.work();
    come(
        &gpu,
        &mut board,
        &finer([20_000, 10_000], [1536, 1024]),
        true,
    )
    .unwrap();
    assert!(asks(&mut board, 1.8).is_empty(), "it is here");
    assert_eq!(board.work(), few, "not near enough to show it");
    // It comes at 2.1x, stays down to 1.9x and doesn't change back and forth between.
    let mut triangles = |zoom| {
        look(&gpu, &mut board, zoom, 0.);
        board.work()
    };
    let far = triangles(2.);
    let near = triangles(2.4);
    assert!(near[0][1] > far[0][1] + 3_000, "{far:?} {near:?}");
    assert_eq!(near[1], far[1], "the shadow is still the lighter copy's");
    assert_eq!(triangles(2.)[0][1], near[0][1]);
    assert!(triangles(4.8)[0][1] > near[0][1] + 5_000);
    assert_eq!(triangles(1.8)[0][1], far[0][1]);
    assert_eq!(triangles(2.)[0][1], far[0][1]);
    board.close_ups = false;
    look(&gpu, &mut board, 4.8, 0.);
    assert!(board.packs_close().is_empty(), "switched off");
}

/// Nobody whose land the seat only remembers is asked for, nor one out of the view.
#[test]
fn only_a_unit_in_sight_and_on_the_screen_asks_for_its_finer_copy() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |tile| tile != HOME);
    look(&gpu, &mut board, 4.8, 0.);
    assert!(board.packs_close().is_empty(), "on remembered land");
    let mut board = country(&gpu, &[HOME + 6], |_| true);
    look(&gpu, &mut board, 4.8, 0.);
    assert!(board.packs_close().is_empty(), "off the screen");
}

#[test]
fn the_finer_copy_moves_and_looks_as_the_lighter_one() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let moments = [
        (0., 0.),
        (1., 0.3),
        (2., 0.35),
        (2., 0.7),
        (4., 0.4),
        (4., 1.),
    ];
    let mut film = |fine: bool| {
        board.close_ups = fine;
        moments.map(|(clip, share)| {
            assert_eq!(stand(&mut board, &[HOME], clip, share, 0.9), 1);
            let picture = look(&gpu, &mut board, 4., 5.);
            (picture, board.work()[0][1])
        })
    };
    let before = film(true);
    come(
        &gpu,
        &mut board,
        &finer([20_000, 10_000], [1536, 1024]),
        true,
    )
    .unwrap();
    let mut film = |fine: bool| {
        board.close_ups = fine;
        moments.map(|(clip, share)| {
            stand(&mut board, &[HOME], clip, share, 0.9);
            let picture = look(&gpu, &mut board, 4., 5.);
            (picture, board.work()[0][1])
        })
    };
    let after = film(true);
    for (k, (a, b)) in before.iter().zip(&after).enumerate() {
        assert!(b.1 > a.1 + 10_000, "{k}: the finer copy is not drawn");
        let off = apart(&a.0, &b.0);
        assert!(off < 250, "{k}: {off} pixels");
    }
    // Switched off, all is as it was.
    let off = film(false);
    assert!(before.iter().zip(&off).all(|(a, b)| apart(&a.0, &b.0) == 0));
}

#[test]
fn a_finer_copy_that_fails_or_goes_leaves_the_map_as_it_was() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let before = look(&gpu, &mut board, 4., 1.);
    let good = finer([12_000, 8_000], [1536, 1024]);
    let relisted = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut files = good.clone();
        let mut list = serde_json::from_slice(&files["manifest.json"]).unwrap();
        change(&mut list);
        files.insert("manifest.json".into(), list.to_string().into_bytes());
        files
    };
    let bad = [
        ("a file missing", {
            let mut files = good.clone();
            files.remove("skin.v");
            files
        }),
        ("another skeleton", relisted(&|l| l["bones"] = 22.into())),
        (
            "another unit's poses",
            relisted(&|l| l["poses_of"] = "unit-archer".into()),
        ),
        (
            "another height",
            relisted(&|l| l["models"]["foot"]["high"] = 60.into()),
        ),
        (
            "too large",
            relisted(&|l| l["paint"]["size"] = serde_json::json!([4096, 4096])),
        ),
    ];
    for (what, files) in &bad {
        assert!(come(&gpu, &mut board, files, true).is_err(), "{what}");
    }
    assert!(come(&gpu, &mut board, &good, false).is_err(), "no picture");
    assert_eq!(apart(&before, &look(&gpu, &mut board, 4., 1.)), 0);
    assert_eq!(board.packs_close(), [CLOSE], "it is still wanted");
    come(&gpu, &mut board, &good, true).unwrap();
    look(&gpu, &mut board, 4., 1.);
    assert!(board.packs_close().is_empty());
    // Off, it is let go of at once. On again, it is asked for again, and the lighter copy shows meanwhile.
    board.close_ups = false;
    look(&gpu, &mut board, 4., 1.);
    board.close_ups = true;
    assert_eq!(apart(&before, &look(&gpu, &mut board, 4., 1.)), 0);
    assert_eq!(board.packs_close(), [CLOSE]);
    come(&gpu, &mut board, &good, true).unwrap();
    look(&gpu, &mut board, 4., 1.);
    assert!(board.work()[0][1] > 10_000);
}

/// Times a close view with 1, 7 and 20 Spearmen, all of them with the budget of a finished pack, against their lighter copies.
#[test]
#[ignore = "takes a quiet machine"]
fn close_unit_timings() {
    let gpu = gpu().unwrap();
    let fine = finer([40_000, 15_000], [2048, 1024]);
    let [x, y] = middle(HOME);
    let away = |t: &i32| (middle(*t)[0] - x).hypot(middle(*t)[1] - y);
    let mut near: Vec<i32> = (0..SIZE[0] * SIZE[1]).collect();
    near.sort_by(|a, b| away(a).total_cmp(&away(b)));
    assert_eq!(near.iter().collect::<BTreeSet<_>>().len(), near.len());
    for count in [1, 7, 20] {
        let mut board = country(&gpu, &near[..count], |_| true);
        let views = [(4.8, 2), (2.4, 2), (4.8, 1)];
        for (zoom, density) in views {
            let size = [1440 * density, 900 * density];
            board
                .set_view([x, y], zoom, 50., 0., [1440., 900.])
                .unwrap();
            gpu.picture_at(&mut board, size, 1.);
            if board.packs_close() == [CLOSE] {
                come(&gpu, &mut board, &fine, true).unwrap();
            }
            let target = gpu.target(size).create_view(&Default::default());
            let mut times = [vec![], vec![]];
            let mut work = [[[0; 2]; 2]; 2];
            // Turn about, so that a machine that slows down slows both.
            for n in 0..160 {
                let k = n / 10 % 2;
                // The switch would let go of the pack.
                board.offer_close("foot", k == 1);
                let start = Instant::now();
                board.draw(&gpu.device, &gpu.queue, &target, size, 1. + n as f32 / 60.);
                (gpu.device.poll(wgpu::PollType::wait_indefinitely())).unwrap();
                if n % 10 > 1 {
                    times[k].push(start.elapsed().as_secs_f64() * 1000.);
                }
                work[k] = board.work();
            }
            let [light, fine] = times.map(|mut t| {
                t.sort_by(f64::total_cmp);
                [t[t.len() / 2], t[t.len() * 95 / 100]]
            });
            println!(
                "{count:2} units, {zoom}x at {size:?}: light {:.1} (95%: {:.1}) ms, {} triangles; fine {:.1} (95%: {:.1}) ms, {} triangles",
                light[0], light[1], work[0][0][1], fine[0], fine[1], work[1][0][1]
            );
        }
    }
}
