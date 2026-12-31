//! Units seen from close by (`board/close_units.rs`), with a finer copy that the test makes from the unit's own pack: more and
//! smaller triangles, which grow bumps and another colour out of it.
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

/// One level of a finer copy: its corners, each with the place it starts from, its triangles, and how many of the last are the coarser
/// copy.
struct Grows {
    corners: Vec<[(Corner, Hold); 2]>,
    sides: Vec<[u16; 3]>,
    under: usize,
}

/// The way out at each place of a mesh: one for all the corners there, or it would open along its edges.
fn ways(corners: &[(Corner, Hold)]) -> impl Fn(&Corner) -> glam::Vec3 + use<> {
    let place = |c: &Corner| c.position.map(|v| (v * 1000.).round() as i32);
    let mut ways: BTreeMap<_, glam::Vec3> = BTreeMap::new();
    for (corner, _) in corners {
        let [x, y, z] = [0, 1, 2].map(|k| f32::from(corner.normal[k]) / 127.);
        *ways.entry(place(corner)).or_default() += glam::vec3(x, y, z);
    }
    move |c| ways[&place(c)].normalize_or_zero()
}

/// The same corner moved so far that way.
fn out((mut corner, hold): (Corner, Hold), way: glam::Vec3, by: f32) -> (Corner, Hold) {
    corner.position = (glam::Vec3::from(corner.position) + way * by).into();
    (corner, hold)
}

/// How far it is from a corner straight in to the other side of the mesh.
fn thick(from: &Corner, way: glam::Vec3, corners: &[(Corner, Hold)], sides: &[[u16; 3]]) -> f32 {
    let p = glam::Vec3::from(from.position);
    let met = |side: &[u16; 3]| {
        let [a, b, c] = side.map(|k| glam::Vec3::from(corners[usize::from(k)].0.position));
        let across = way.cross(c - a);
        let by = 1. / (b - a).dot(across);
        let turned = (p - a).cross(b - a);
        let [u, v, far] =
            [(p - a).dot(across), way.dot(turned), (c - a).dot(turned)].map(|v| v * by);
        (u >= 0. && v >= 0. && u + v <= 1. && far > 0.02).then_some(far)
    };
    sides.iter().filter_map(met).fold(f32::INFINITY, f32::min)
}

/// A level that grows out of this one: finer, with bumps so high. As tools/art/tabletop/grow.py lays them, each copy lies just under the
/// other where that one shows, and the coarser one goes in as deep as the dips, but not through a thin part.
fn grow(coarse: &(Vec<(Corner, Hold)>, Vec<[u16; 3]>), triangles: usize, high: f32) -> Grows {
    let bump = |c: &Corner| {
        let wave = c.position.map(|v| (2.5 * v).sin());
        high * (wave[0] + wave[1] + wave[2]) / 3.
    };
    let (mut fine, mut sides) = coarse.clone();
    refine(&mut fine, &mut sides, triangles);
    let way = ways(&fine);
    let mut corners: Vec<_> = (fine.iter())
        .map(|&c| [bump(&c.0), -0.04].map(|by| out(c, way(&c.0), by)))
        .collect();
    let first = corners.len();
    corners.extend((coarse.0.iter()).map(|&c| {
        // Its open sky says by its sign that it is the coarser copy's.
        let mut start = c;
        start.0.normal[3] = -start.0.normal[3].max(1);
        let (way, bump) = (way(&c.0), bump(&c.0));
        let deep = (high + bump).min(0.4 * thick(&c.0, -way, &fine, &sides));
        [out(c, way, bump - 0.04 - deep), start]
    }));
    let under = |side: &[u16; 3]| side.map(|k| u16::try_from(first + usize::from(k)).unwrap());
    sides.extend(coarse.1.iter().map(under));
    Grows {
        corners,
        sides,
        under: coarse.1.len(),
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
    let light = (
        own[part("corners")].to_vec(),
        indices[part("indices")].as_chunks::<3>().0.to_vec(),
    );
    let first = grow(&light, triangles[1], 0.3);
    let whole = first.sides.len() - first.under;
    let named = usize::from(*first.sides[..whole].as_flattened().iter().max().unwrap()) + 1;
    let grown = first.corners[..named].iter().map(|c| c[0]).collect();
    let finest = grow(&(grown, first.sides[..whole].to_vec()), triangles[0], 0.3);
    let (mut mesh, mut order) = (Vec::<[(Corner, Hold); 2]>::new(), Vec::<u16>::new());
    let levels = [finest, first].map(|level| {
        let from = [mesh.len(), order.len()];
        mesh.extend(&level.corners);
        order.extend(level.sides.as_flattened());
        serde_json::json!({"corners": [from[0], level.corners.len()], "indices": [from[1], 3 * level.sides.len()], "under": 3 * level.under})
    });
    list["models"]["foot"]["levels"] = levels.to_vec().into();
    list["paint"]["size"] = paint.to_vec().into();
    list["format"] = 2.into();
    list["poses_of"] = "unit-foot".into();
    list["grows_from"] = "unit-foot".into();
    for key in ["poses", "clips", "gait", "base"] {
        list.as_object_mut().unwrap().remove(key);
    }
    files.remove("poses.f32");
    for (k, names) in [["mesh.v", "skin.v"], ["from.v", "from.s"]]
        .iter()
        .enumerate()
    {
        let corners: Vec<Corner> = mesh.iter().map(|c| c[k].0).collect();
        let mut starts = corners.clone();
        // In a start, the last byte is how late the corner goes: a slow wave through the figure.
        for c in &mut starts {
            let [x, y, z] = c.position;
            let wave = (0.31 * z).sin() * (0.19 * x - 0.27 * y + 0.11 * z).cos();
            c.extra[3] = (127.5 + 127.5 * wave) as u8;
        }
        let holds: Vec<Hold> = mesh.iter().map(|c| c[k].1).collect();
        let corners = if k == 0 { corners } else { starts };
        files.insert(names[0].into(), bytemuck::cast_slice(&corners).to_vec());
        files.insert(names[1].into(), bytemuck::cast_slice(&holds).to_vec());
    }
    files.insert("mesh.i".into(), bytemuck::cast_slice(&order).to_vec());
    files.insert("manifest.json".into(), list.to_string().into_bytes());
    files
}

/// The finer copy that `LEGATUM_CLOSE_PACK` names, packed by tools/art/tabletop/pack.py, or the test's own.
fn given(triangles: [usize; 2]) -> (Option<PathBuf>, Files) {
    let Some(folder) = std::env::var_os("LEGATUM_CLOSE_PACK").map(PathBuf::from) else {
        return (None, finer(triangles, [2048, 1024]));
    };
    let files = std::fs::read_dir(&folder).unwrap().map(|e| {
        let e = e.unwrap();
        (
            e.file_name().into_string().unwrap(),
            std::fs::read(e.path()).unwrap(),
        )
    });
    let files = files.collect();
    (Some(folder), files)
}

/// The finer copy comes. Its sheet is the lighter one's with red and blue changed over, or the one in this folder.
fn come_from(
    gpu: &Gpu,
    board: &mut Board,
    folder: Option<&Path>,
    files: &Files,
    paint: bool,
) -> Result<(), String> {
    let (d, q) = (&gpu.device, &gpu.queue);
    board.install_pack(d, q, CLOSE, files, &|file, [w, h], to| {
        let from = folder.map_or_else(|| light().0, Path::to_path_buf);
        let picture = image::open(from.join(file)).map_err(|e| e.to_string())?;
        let picture = picture.resize_exact(w, h, image::imageops::FilterType::Triangle);
        let mut picture = picture.to_rgba8();
        if folder.is_none() {
            picture.pixels_mut().for_each(|p| p.0.swap(0, 2));
        }
        gpu.send(to, &picture);
        paint.then_some(()).ok_or("no picture".into())
    })
}

fn come(gpu: &Gpu, board: &mut Board, files: &Files, paint: bool) -> Result<(), String> {
    come_from(gpu, board, None, files, paint)
}

/// Let a copy that has just come catch up with the view.
fn settle(gpu: &Gpu, board: &mut Board) {
    (0..32).for_each(|n| drop(look(gpu, board, 4.8, n as f32 / 10.)));
}

/// How many triangles more the view takes on the first board than on the second, which has no finer copy. What lies round the unit is in
/// both.
fn more(gpu: &Gpu, boards: &mut [Board; 2], zoom: f32) -> usize {
    let [fine, plain] = boards.each_mut().map(|board| {
        look(gpu, board, zoom, 5.);
        board.work()
    });
    assert_eq!(fine[1], plain[1], "the shadow is the lighter copy's");
    fine[0][1] - plain[0][1]
}

/// The zooms, next to each other, between which the view comes to take so many triangles more.
fn turning_point(gpu: &Gpu, boards: &mut [Board; 2], mut zoom: [f32; 2], than: usize) -> [f32; 2] {
    let ends = zoom.map(|z| more(gpu, boards, z) > than);
    assert_eq!(ends, [false, true], "nothing turns there");
    while zoom[1] - zoom[0] > 1e-4 {
        let half = f32::midpoint(zoom[0], zoom[1]);
        zoom[usize::from(more(gpu, boards, half) > than)] = half;
    }
    zoom
}

/// How far two pictures are apart, in the mean over all their pixels.
fn change(a: &image::RgbaImage, b: &image::RgbaImage) -> f64 {
    let off = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| {
        (0..3).map(|k| u64::from(a[k].abs_diff(b[k]))).sum::<u64>()
    };
    a.pixels().zip(b.pixels()).map(off).sum::<u64>() as f64 / f64::from(a.width() * a.height())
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
    settle(&gpu, &mut board);
    // Its detail grows with the zoom and goes the same way back. In so small a window the unit shows a little larger than the zoom says.
    let mut boards = [board, country(&gpu, &[HOME], |_| true)];
    let zooms = [1.7, 2.2, 4.9];
    let way = zooms.map(|zoom| more(&gpu, &mut boards, zoom));
    assert!(way[0] == 0 && way[1] > 8_000 && way[2] > 12_000, "{way:?}");
    let back = [2, 1, 0].map(|k| more(&gpu, &mut boards, zooms[k]));
    assert_eq!(back, [way[2], way[1], way[0]]);
    let [mut board, _] = boards;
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

/// Standing, on the march, in the middle of a blow and falling, each seen from three sides. As a level begins to grow it is the coarser
/// copy, to the eye.
#[test]
fn a_finer_copy_starts_as_the_lighter_one_however_it_moves() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let clips = [
        (0., 0.),
        (1., 0.3),
        (2., 0.35),
        (2., 0.7),
        (4., 0.4),
        (4., 0.8),
    ];
    let moments: Vec<_> = (clips.iter())
        .flat_map(|&(clip, share)| [0.4, 2.5, 4.6].map(|turn| (clip, share, turn)))
        .collect();
    let film = |board: &mut Board, zoom: f32| -> Vec<_> {
        let picture = |&(clip, share, turn): &(f32, f32, f32)| {
            assert_eq!(stand(board, &[HOME], clip, share, turn), 1);
            (look(&gpu, board, zoom, 5.), board.work()[0][1])
        };
        moments.iter().map(picture).collect()
    };
    // By the test's own copy, or a packed one that `LEGATUM_CLOSE_PACK` names.
    let (folder, fine) = given([20_000, 10_000]);
    come_from(&gpu, &mut board, folder.as_deref(), &fine, true).unwrap();
    settle(&gpu, &mut board);
    let mut boards = [board, country(&gpu, &[HOME], |_| true)];
    let first = turning_point(&gpu, &mut boards, [1.7, 2.2], 0);
    let coarser = more(&gpu, &mut boards, 2.3);
    let second = turning_point(&gpu, &mut boards, [2.3, 3.4], coarser);
    let [mut board, mut other] = boards;
    // The first level against the lighter copy in the very same view.
    let (a, b) = (film(&mut other, first[1]), film(&mut board, first[1]));
    let mut far = vec![];
    for (k, (a, b)) in a.iter().zip(&b).enumerate() {
        assert!(b.1 > a.1 + 3_000, "{:?}: nothing new is drawn", moments[k]);
        far.push([apart(&a.0, &b.0), 0]);
    }
    // The second against the first, fully grown, in the view next to it. What that step alone changes shows on the lighter copy.
    let [fine, plain] = [&mut board, &mut other].map(|b| second.map(|zoom| film(b, zoom)));
    for k in 0..moments.len() {
        let step = |film: &[Vec<(image::RgbaImage, usize)>; 2]| apart(&film[0][k].0, &film[1][k].0);
        assert!(fine[1][k].1 > fine[0][k].1 + 3_000, "{:?}", moments[k]);
        far.push([step(&fine), step(&plain)]);
    }
    println!("pixels apart as each level begins, and by the step alone: {far:?}");
    // Of 312,000. The first level starts as the lighter copy: a finished Spearman is 23 apart at most, this one 11. Between the two finer
    // levels a finished Spearman is 26 apart and this one, with its rough bumps, about 100. It was over 1,000 while the coarser copy still
    // showed through as it went.
    let worst = |level: &[[usize; 2]]| {
        level
            .iter()
            .map(|[own, step]| own.saturating_sub(*step))
            .max()
    };
    let [first, second] = [0, 1].map(|k| worst(&far[k * moments.len()..(k + 1) * moments.len()]));
    assert!(
        first <= Some(25) && second <= Some(130),
        "{first:?} {second:?} pixels: {far:?}"
    );
    // Grown, it is another.
    let grown = film(&mut board, 4.9);
    board.close_ups = false;
    let plain = film(&mut board, 4.9);
    assert!(
        grown
            .iter()
            .zip(&plain)
            .all(|(a, b)| apart(&a.0, &b.0) > 2_000)
    );
}

/// A slow zoom in, a hundredth nearer in each frame, with the finer copy and without.
#[test]
fn no_frame_of_a_slow_zoom_changes_much_more_than_those_round_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let mut zooms = vec![1.7_f32];
    while zooms[zooms.len() - 1] < 5. {
        zooms.push(zooms[zooms.len() - 1] * 1.01);
    }
    let film =
        |board: &mut Board| -> Vec<_> { zooms.iter().map(|&z| look(&gpu, board, z, 5.)).collect() };
    let steps = |film: &[image::RgbaImage]| -> Vec<_> {
        film.windows(2).map(|w| change(&w[0], &w[1])).collect()
    };
    let light = film(&mut board);
    come(
        &gpu,
        &mut board,
        &finer([20_000, 10_000], [1536, 1024]),
        true,
    )
    .unwrap();
    settle(&gpu, &mut board);
    let fine = film(&mut board);
    // What the zoom alone changes is in both.
    let more: Vec<_> = steps(&fine)
        .iter()
        .zip(steps(&light))
        .map(|(a, b)| a - b)
        .collect();
    for k in 2..more.len() - 2 {
        let round = [k - 2, k - 1, k + 1, k + 2].map(|n| more[n]);
        let most = round.into_iter().fold(0., f64::max);
        assert!(
            more[k] < most + 0.12,
            "at {}: {:.3} among {round:.3?}",
            zooms[k],
            more[k]
        );
    }
    let apart = change(&fine[fine.len() - 1], &light[light.len() - 1]);
    assert!(apart > 0.5, "it grew nothing: {apart}");
}

#[test]
fn a_finer_copy_that_comes_late_grows_from_the_lighter_one() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    let before = look(&gpu, &mut board, 4.8, 5.);
    come(
        &gpu,
        &mut board,
        &finer([20_000, 10_000], [1536, 1024]),
        true,
    )
    .unwrap();
    let film: Vec<_> = (0..70).map(|_| look(&gpu, &mut board, 4.8, 5.)).collect();
    let whole = change(&before, &film[69]);
    let mut last = &before;
    for (k, picture) in film.iter().enumerate() {
        let step = change(last, picture);
        assert!(step < whole / 6., "frame {k}: {step:.3} of {whole:.3}");
        last = picture;
    }
    assert_eq!(change(&film[68], &film[69]), 0., "it is still growing");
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
        ("no starts", {
            let mut files = good.clone();
            files.remove("from.v");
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
    settle(&gpu, &mut board);
    assert!(board.work()[0][1] > 10_000);
}

/// Times a close view with 1, 7 and 20 Spearmen, all of them with the budget of a finished pack, against their lighter copies.
#[test]
#[ignore = "takes a quiet machine"]
fn close_unit_timings() {
    let gpu = gpu().unwrap();
    let (folder, fine) = given([40_000, 15_000]);
    let [x, y] = middle(HOME);
    let away = |t: &i32| (middle(*t)[0] - x).hypot(middle(*t)[1] - y);
    let mut near: Vec<i32> = (0..SIZE[0] * SIZE[1]).collect();
    near.sort_by(|a, b| away(a).total_cmp(&away(b)));
    assert_eq!(near.iter().collect::<BTreeSet<_>>().len(), near.len());
    for count in [1, 7, 20] {
        let mut board = country(&gpu, &near[..count], |_| true);
        let views = [(4.9, 2), (4., 2), (2.6, 2), (4.8, 1)];
        for (zoom, density) in views {
            let size = [1440 * density, 900 * density];
            board
                .set_view([x, y], zoom, 50., 0., [1440., 900.])
                .unwrap();
            gpu.picture_at(&mut board, size, 1.);
            if board.packs_close() == [CLOSE] {
                come_from(&gpu, &mut board, folder.as_deref(), &fine, true).unwrap();
            }
            (0..32).for_each(|n| drop(gpu.picture_at(&mut board, size, n as f32 / 10.)));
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

/// Films a slow zoom from 1.25x to 4.8x and back, into the folder `LEGATUM_FILM`, and lists how much each frame changes with the finer
/// copy and with the lighter one alone.
#[test]
#[ignore = "makes films"]
fn close_unit_films() {
    let gpu = gpu().unwrap();
    let to = PathBuf::from(std::env::var_os("LEGATUM_FILM").unwrap());
    let (folder, fine) = given([40_000, 15_000]);
    let bring = |board: &mut Board| come_from(&gpu, board, folder.as_deref(), &fine, true).unwrap();
    let frames = 120;
    let densities =
        std::env::var("LEGATUM_DENSITY").map_or(vec![1, 2], |d| vec![d.parse().unwrap()]);
    for density in densities {
        for (what, clip) in [("stands", 0.), ("marches", 1.), ("late", 0.)] {
            let late = what == "late";
            let mut boards = [0, 1].map(|_| country(&gpu, &[HOME], |_| true));
            let mut last: [Option<image::RgbaImage>; 2] = [None, None];
            let name = format!("{what}-{density}");
            let own = to.join(&name);
            std::fs::create_dir_all(&own).unwrap();
            let mut list = String::from("frame,zoom,fine,light\n");
            for n in 0..2 * frames {
                let near = 1. - (n as f32 / frames as f32 - 1.).abs();
                let zoom = if late {
                    4.8
                } else {
                    1.25 * (4.8_f32 / 1.25).powf(near)
                };
                let seconds = 1. + n as f32 / 30.;
                let steps = [0, 1].map(|k| {
                    let board = &mut boards[k];
                    stand(board, &[HOME], clip, (n as f32 / 30.).fract(), 0.9);
                    let [x, y] = middle(HOME);
                    board
                        .set_view([x, y - 14.], zoom, 50., 0., [400., 340.])
                        .unwrap();
                    let picture = gpu.picture_at(board, [400 * density, 340 * density], seconds);
                    if k == 0 && !board.packs_close().is_empty() && (!late || n == 10) {
                        bring(board);
                    }
                    let step = last[k].as_ref().map_or(0., |l| change(l, &picture));
                    if k == 0 {
                        picture.save(own.join(format!("{n:04}.png"))).unwrap();
                    }
                    last[k] = Some(picture);
                    step
                });
                list += &format!("{n},{zoom:.4},{:.4},{:.4}\n", steps[0], steps[1]);
                if late && n == 60 {
                    break;
                }
            }
            std::fs::write(to.join(format!("{name}.csv")), list).unwrap();
        }
    }
}
