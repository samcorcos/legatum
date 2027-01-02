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

/// The same corner moved by so much.
fn out((mut corner, hold): (Corner, Hold), by: glam::Vec3) -> (Corner, Hold) {
    corner.position = (glam::Vec3::from(corner.position) + by).into();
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
    // One way for all that lies there, or the inner side of thin cloth would come through the outer one.
    // The stone and the soles on it stay as they are.
    let bump = |c: &Corner| {
        let high = if c.position[2] < 2.8 { 0. } else { high };
        let [x, y, z] = c.position.map(|v| (2.5 * v).sin());
        glam::vec3(y, z, x) * high / 3_f32.sqrt()
    };
    let (mut fine, mut sides) = coarse.clone();
    refine(&mut fine, &mut sides, triangles);
    let way = ways(&fine);
    let mut corners: Vec<_> = (fine.iter())
        .map(|&c| [bump(&c.0), way(&c.0) * -0.04].map(|by| out(c, by)))
        .collect();
    let first = corners.len();
    corners.extend((coarse.0.iter()).map(|&c| {
        // Its open sky says by its sign that it is the coarser copy's.
        let mut start = c;
        start.0.normal[3] = -start.0.normal[3].max(1);
        let (way, bump) = (way(&c.0), bump(&c.0));
        let deep = (high + bump.dot(way)).min(0.4 * thick(&c.0, -way, &fine, &sides));
        [out(c, bump - way * (0.04 + deep)), start]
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
        let holds: Vec<Hold> = mesh.iter().map(|c| c[k].1).collect();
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

/// The finer copy comes. Its sheet is the lighter one's, but paler, or the one in this folder.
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
            let pale = |v: u8| 255 - ((255 - u32::from(v)) * 11 / 20) as u8;
            picture.pixels_mut().for_each(|p| {
                let [r, g, b, a] = p.0;
                p.0 = [pale(r), pale(g), pale(b), a];
            });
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

/// Open land as this seat sees it.
fn plains(seat: u8, live: impl Fn(i32) -> bool) -> serde_json::Value {
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| ("Plains", live(i), 0))
        .collect();
    serde_json::json!({"format": FORMAT, "seat": seat, "size": SIZE, "tiles": tiles, "wonders": []})
}

/// Open land with a Spearman on each of these hexes.
fn country(gpu: &Gpu, homes: &[i32], live: impl Fn(i32) -> bool) -> Board {
    let land = plains(0, live);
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
    stand_fading(board, homes, clip, share, turn, 0.)
}

/// Those on one hex stand beside each other.
fn stand_fading(
    board: &mut Board,
    homes: &[i32],
    clip: f32,
    share: f32,
    turn: f32,
    fade: f32,
) -> usize {
    let rows = homes.iter().enumerate().flat_map(|(k, &home)| {
        let before = homes[..k].iter().filter(|&&h| h == home).count();
        let [x, y] = middle(home);
        let (unit, home, x) = (k as f32, home as f32, x + 9. * before as f32);
        [
            unit, home, x, y, turn, 1., clip, share, 1., 0., fade, x, y, x, y, 0., 0.,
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

/// The most of those in one small part of the picture, as large as a face.
fn crowded(a: &image::RgbaImage, b: &image::RgbaImage) -> usize {
    let mut cells = BTreeMap::<[u32; 2], usize>::new();
    for (x, y, p) in a.enumerate_pixels() {
        if (0..3).any(|k| p[k].abs_diff(b.get_pixel(x, y)[k]) > 24) {
            // Cells of 24 that lie half over each other.
            for [i, j] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                *cells.entry([x / 12 + i, y / 12 + j]).or_default() += 1;
            }
        }
    }
    cells.into_values().max().unwrap_or(0)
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
    look(&gpu, &mut board, 4.8, 5.);
    come_from(&gpu, &mut board, folder.as_deref(), &fine, true).unwrap();
    settle(&gpu, &mut board);
    let mut boards = [board, country(&gpu, &[HOME], |_| true)];
    let first = turning_point(&gpu, &mut boards, [1.7, 2.2], 0);
    let coarser = more(&gpu, &mut boards, 2.3);
    let second = turning_point(&gpu, &mut boards, [2.3, 3.4], coarser);
    let [mut board, mut other] = boards;
    // The first level against the lighter copy in the very same view.
    let (a, b) = (film(&mut other, first[1]), film(&mut board, first[1]));
    let (mut far, mut close) = (vec![], vec![]);
    for (k, (a, b)) in a.iter().zip(&b).enumerate() {
        assert!(b.1 > a.1 + 3_000, "{:?}: nothing new is drawn", moments[k]);
        far.push([apart(&a.0, &b.0), 0]);
        close.push(crowded(&a.0, &b.0));
    }
    // The second against the first, fully grown, in the view next to it. What that step alone changes shows on the lighter copy.
    let [fine, plain] = [&mut board, &mut other].map(|b| second.map(|zoom| film(b, zoom)));
    for k in 0..moments.len() {
        let step = |film: &[Vec<(image::RgbaImage, usize)>; 2]| apart(&film[0][k].0, &film[1][k].0);
        assert!(fine[1][k].1 > fine[0][k].1 + 3_000, "{:?}", moments[k]);
        far.push([step(&fine), step(&plain)]);
        close.push(crowded(&fine[0][k].0, &fine[1][k].0));
    }
    println!("in one small part of the picture: {close:?}");
    println!("pixels apart as each level begins, and by the step alone: {far:?}");
    // Of 312,000. The first level starts as the lighter copy: a finished Spearman is 23 apart at most, this one 11. Between the two finer
    // levels a finished Spearman is 26 apart and this one, with its rough bumps, about 100. It was over 1,000 while the coarser copy still
    // showed through as it went.
    let most = if folder.is_some() { 32 } else { 130 };
    let worst = |level: &[[usize; 2]]| {
        level
            .iter()
            .map(|[own, step]| own.saturating_sub(*step))
            .max()
    };
    let [first, second] = [0, 1].map(|k| worst(&far[k * moments.len()..(k + 1) * moments.len()]));
    assert!(
        first <= Some(25) && second <= Some(most),
        "{first:?} {second:?} pixels: {far:?}"
    );
    // Nor may what changes lie close together, as on a face or a weapon: a finished Spearman has 17 at most, this one 49.
    let most = if folder.is_some() { 24 } else { 60 };
    assert!(
        close.iter().all(|&n| n <= most),
        "close together: {close:?}"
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
        // The most is where the two copies change places half way: 0.17 of it all on this rough copy. A switch would be 1.
        assert!(step < whole / 5., "frame {k}: {step:.3} of {whole:.3}");
        last = picture;
    }
    assert_eq!(change(&film[68], &film[69]), 0., "it is still growing");
}

/// The least and the most of each colour within so many pixels.
fn spread(picture: &image::RgbaImage, far: u32) -> [image::RgbaImage; 2] {
    let (w, h) = picture.dimensions();
    let pick = |from: &image::RgbaImage, along: [u32; 2], most: bool| {
        image::RgbaImage::from_fn(w, h, |x, y| {
            let (x, y) = (x as i32, y as i32);
            let mut out = *from.get_pixel(x as u32, y as u32);
            for n in -(far as i32)..=far as i32 {
                let [i, j] = [x + n * along[0] as i32, y + n * along[1] as i32];
                if i < 0 || j < 0 || i >= w as i32 || j >= h as i32 {
                    continue;
                }
                let own = from.get_pixel(i as u32, j as u32);
                for k in 0..4 {
                    out[k] = if most {
                        out[k].max(own[k])
                    } else {
                        out[k].min(own[k])
                    };
                }
            }
            out
        })
    };
    [false, true].map(|most| pick(&pick(picture, [1, 0], most), [0, 1], most))
}

/// On its way a unit shows nothing that is in none of its copies: no hole, and nothing of its inside.
#[test]
fn nothing_strange_shows_while_a_unit_grows() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (folder, fine) = given([20_000, 10_000]);
    let mut worst = vec![];
    let one: &[i32] = &[HOME];
    let cases = [
        (one, 0., 0., 0.9, 0.),
        (one, 2., 0.35, 0.4, 0.),
        (one, 1., 0.3, 2.5, 0.),
        // One who fades away where he fell, and two on one hex.
        (one, 4., 1., 0.9, 0.4),
        (&[HOME; 2], 2., 0.6, 4.6, 0.),
    ];
    for (homes, clip, share, turn, fade) in cases {
        let mut board = country(&gpu, homes, |_| true);
        let there = stand_fading(&mut board, homes, clip, share, turn, fade);
        assert_eq!(there, homes.len());
        let mut film = vec![look(&gpu, &mut board, 4.8, 5.)];
        come_from(&gpu, &mut board, folder.as_deref(), &fine, true).unwrap();
        film.extend((0..70).map(|_| look(&gpu, &mut board, 4.8, 5.)));
        // One that comes late grows each level in half a second, by a clock that counts 60 frames.
        let ends = [0, 30, 31, 70].map(|k| spread(&film[k], 8));
        let strange = |p: &image::RgbaImage| {
            let out = |x: u32, y: u32| {
                let own = p.get_pixel(x, y);
                (0..3).any(|k| {
                    let low = ends.iter().map(|e| e[0].get_pixel(x, y)[k]).min().unwrap();
                    let high = ends.iter().map(|e| e[1].get_pixel(x, y)[k]).max().unwrap();
                    i32::from(own[k]) < i32::from(low) - 16
                        || i32::from(own[k]) > i32::from(high) + 16
                })
            };
            (0..p.width() * p.height())
                .filter(|i| out(i % p.width(), i / p.width()))
                .count()
        };
        let all: Vec<_> = film[1..64].iter().map(strange).collect();
        println!("strange pixels, frame by frame: {all:?}");
        if let Some(to) = std::env::var_os("LEGATUM_FILM").map(PathBuf::from) {
            let most = (0..all.len()).max_by_key(|&k| all[k]).unwrap() + 1;
            for k in [0, most, 30, 70] {
                let name = format!("strange-{clip}-{turn}-{k:02}.png");
                film[k].save(to.join(name)).unwrap();
            }
        }
        worst.push(all.into_iter().max().unwrap());
    }
    // Of 312,000. It was up to 831 on a finished Spearman, with the back of his shield and his body showing through his clothes.
    let most = if folder.is_some() { 80 } else { 40 };
    assert!(worst.iter().all(|&n| n <= most), "{worst:?}");
}

/// The stone in the pack never shows, and the ring, the shadow and the land in front of him stay as they were, from far off and close
/// by, and all the while he grows.
#[test]
fn he_stands_on_the_land_in_his_ring_as_he_grows() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (folder, fine) = given([20_000, 10_000]);
    let mut worst = vec![];
    for zoom in [1.25, 2.4, 4.8] {
        let mut board = country(&gpu, &[HOME], |_| true);
        stand(&mut board, &[HOME], 0., 0., 0.9);
        let before = look(&gpu, &mut board, zoom, 5.);
        // The land just in front of him, where his ring lies and the stone would.
        let [x, y] = middle(HOME);
        let (view, ground) = (*board.view().unwrap(), board.ground(x, y));
        let near = |i: u32, j: u32| {
            let to = view.level([i as f32 / 2., j as f32 / 2.], ground);
            to.is_some_and(|[a, b]| b - y > 4. && (a - x).hypot(b - y) < 14.)
        };
        let all = (0..520).flat_map(|j| (0..600).map(move |i| (i, j)));
        let front: Vec<_> = all.filter(|&(i, j)| near(i, j)).collect();
        assert!(front.len() > 200, "{zoom}: {}", front.len());
        look(&gpu, &mut board, 4.8, 5.);
        come_from(&gpu, &mut board, folder.as_deref(), &fine, true).unwrap();
        let off = |now: &image::RgbaImage| {
            let far = |&&(i, j): &&(u32, u32)| {
                let (a, b) = (now.get_pixel(i, j), before.get_pixel(i, j));
                (0..3).any(|k| a[k].abs_diff(b[k]) > 24)
            };
            front.iter().filter(far).count() as f64 / front.len() as f64
        };
        let film: Vec<_> = (0..64).map(|_| look(&gpu, &mut board, zoom, 5.)).collect();
        if let Some(to) = std::env::var_os("LEGATUM_FILM").map(PathBuf::from) {
            for (k, now) in [&before, &film[15], &film[30], &film[45], &film[63]]
                .iter()
                .enumerate()
            {
                now.save(to.join(format!("ring-{zoom}-{k}.png"))).unwrap();
            }
        }
        worst.push(film.iter().map(off).fold(0., f64::max));
    }
    println!("of the land in front of him, changed: {worst:?}");
    // His foot stands there: 0.01 of it on a finished Spearman, and 0.054 with this one's paler foot.
    let most = if folder.is_some() { 0.02 } else { 0.08 };
    assert!(
        worst[0] == 0. && worst.iter().all(|&w| w < most),
        "{worst:?}"
    );
}

/// The shaders of the finer copies hold up neither the first picture nor the first zoom, and getting them ready shows nowhere.
#[test]
fn its_shaders_are_ready_before_the_first_zoom() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[HOME], |_| true);
    look(&gpu, &mut board, 1.25, 5.);
    assert!(!board.warmed_close(), "the first picture waited for them");
    let before = look(&gpu, &mut board, 1.25, 5.);
    for _ in 0..8 {
        if !board.warmed_close() {
            assert!(board.rising(), "nothing asks for the next picture");
        }
        assert_eq!(apart(&before, &look(&gpu, &mut board, 1.25, 5.)), 0);
    }
    assert!(board.warmed_close() && board.packs_close().is_empty());
}

/// Without a unit that has a finer copy the map comes to rest, and the shaders are still made once one comes.
#[test]
fn a_map_without_such_a_unit_rests_until_one_comes() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = country(&gpu, &[], |_| true);
    for _ in 0..4 {
        look(&gpu, &mut board, 1.25, 5.);
        assert!(!board.rising() && !board.warmed_close());
    }
    let spearman = serde_json::json!([0, [{"id": 1, "kind": "Spearman", "faction": null, "raider": false, "color": [20, 80, 100, 255]}]]);
    board.update_units(&spearman.to_string()).unwrap();
    gpu.packs(&mut board);
    stand(&mut board, &[HOME], 0., 0., 0.);
    // Every frame of it asks for the next, and the last for none.
    look(&gpu, &mut board, 1.25, 5.);
    let mut frames = 0;
    while board.rising() {
        look(&gpu, &mut board, 1.25, 5.);
        frames += 1;
        assert!(frames < 9, "it never comes to rest");
    }
    assert!(board.warmed_close());
}

/// The page asks for packs as soon as one is in, and again for one that failed, before the next picture.
#[test]
fn nothing_is_asked_for_twice_nor_for_the_seat_before() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let good = finer([12_000, 8_000], [1536, 1024]);
    let mut board = country(&gpu, &[HOME], |_| true);
    look(&gpu, &mut board, 4.8, 5.);
    assert_eq!(board.packs_close(), [CLOSE]);
    come(&gpu, &mut board, &good, true).unwrap();
    assert!(board.packs_close().is_empty(), "before the next picture");
    settle(&gpu, &mut board);
    let grown = look(&gpu, &mut board, 4.8, 5.);
    // A second one that was still on its way is not taken in: it would start to grow from nothing again.
    come(&gpu, &mut board, &good, true).unwrap();
    assert_eq!(apart(&grown, &look(&gpu, &mut board, 4.8, 5.)), 0);

    let mut board = country(&gpu, &[HOME], |_| true);
    look(&gpu, &mut board, 4.8, 5.);
    assert!(come(&gpu, &mut board, &good, false).is_err());
    assert_eq!(board.packs_close(), [CLOSE], "it may be tried again");
    let other = plains(1, |tile| tile != HOME).to_string();
    board.update(&gpu.device, &other).unwrap();
    assert!(board.packs_close().is_empty(), "the last seat saw him");
    look(&gpu, &mut board, 4.8, 5.);
    assert!(board.packs_close().is_empty());
    // What was on its way for the last seat changes nothing for this one, nor for the first as it comes back.
    come(&gpu, &mut board, &good, true).unwrap();
    board
        .update(&gpu.device, &plains(0, |_| true).to_string())
        .unwrap();
    let spearman = serde_json::json!([0, [{"id": 1, "kind": "Spearman", "faction": null, "raider": false, "color": [20, 80, 100, 255]}]]);
    board.update_units(&spearman.to_string()).unwrap();
    stand(&mut board, &[HOME], 0., 0., 0.);
    look(&gpu, &mut board, 4.8, 5.);
    assert_eq!(board.packs_close(), [CLOSE]);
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
    let level = |k: usize, what: &str, new: serde_json::Value| {
        relisted(&|l| l["models"]["foot"]["levels"][k][what] = new.clone())
    };
    let bad = [
        (
            "nothing to grow from",
            relisted(&|l| {
                l["format"] = 1.into();
                l.as_object_mut().unwrap().remove("grows_from");
            }),
        ),
        (
            "grows from another unit",
            relisted(&|l| l["grows_from"] = "unit-archer".into()),
        ),
        (
            "one level",
            relisted(&|l| {
                l["models"]["foot"]["levels"]
                    .as_array_mut()
                    .unwrap()
                    .truncate(1)
            }),
        ),
        ("no coarser copy below", level(1, "under", 0.into())),
        ("something else below", level(0, "under", 3.into())),
        ("too many corners", {
            let mut files = good.clone();
            for (file, size) in [("mesh.v", 24), ("from.v", 24), ("skin.v", 8), ("from.s", 8)] {
                let bytes = files.get_mut(file).unwrap();
                let last = bytes[bytes.len() - size..].to_vec();
                (0..70_000).for_each(|_| bytes.extend(&last));
            }
            let all = files["mesh.v"].len() / 24;
            let mut list: serde_json::Value =
                serde_json::from_slice(&files["manifest.json"]).unwrap();
            let own = &mut list["models"]["foot"]["levels"][1]["corners"];
            let first = own[0].as_u64().unwrap();
            own[1] = (all as u64 - first).into();
            files.insert("manifest.json".into(), list.to_string().into_bytes());
            files
        }),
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
        let refused = come(&gpu, &mut board, files, true);
        assert!(refused.is_err(), "{what}");
        println!("{what}: {}", refused.unwrap_err());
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

/// A unit beside a town: one view asks for both finer packs, both grow in it without a leap, and both are let go of together.
#[test]
fn a_unit_and_a_town_grow_in_one_view() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    const TOWN: &str = "town-ancient-close";
    let good = finer([12_000, 8_000], [1536, 1024]);
    let mut board = country(&gpu, &[HOME], |_| true);
    let city = serde_json::json!([0, [(HOME + 1, 10, 1, 1, "Rome", 1, 1, 0)]]);
    board.update_cities(&city.to_string()).unwrap();
    gpu.packs(&mut board);
    look(&gpu, &mut board, 1.25, 5.);
    // The shaders of both get ready, though no finer pack is here yet, and then the map rests.
    let ready = (0..9).find(|_| {
        look(&gpu, &mut board, 1.25, 5.);
        board.warmed_close()
    });
    assert!(ready.is_some());
    // By now the dust of the new town is gone. The clock goes on by the frame, as on the page.
    let mut now = 9.;
    let mut next = |board: &mut Board| {
        now += 1. / 60.;
        look(&gpu, board, 4., now)
    };
    let light = next(&mut board);
    let asks: BTreeSet<_> = board.packs_close().into_iter().collect();
    assert_eq!(asks, [TOWN, CLOSE].map(String::from).into());
    gpu.install(&mut board, &[TOWN.into()]);
    assert_eq!(
        board.packs_close(),
        [CLOSE],
        "the other one is still to come"
    );
    come(&gpu, &mut board, &good, true).unwrap();
    assert!(board.packs_close().is_empty());
    let mut film = vec![light];
    while film.len() < 2 || board.rising() {
        film.push(next(&mut board));
        assert!(film.len() < 99, "it never comes to rest");
    }
    let whole = change(&film[0], &film[film.len() - 1]);
    let steps: Vec<_> = film.windows(2).map(|w| change(&w[0], &w[1])).collect();
    let most = steps.iter().copied().fold(0., f64::max);
    assert!(
        most * 5. < whole,
        "{most} of {whole} in one frame: {steps:?}"
    );
    // Each of them has changed by itself: the unit in the middle of the view, and the town beside it.
    let both = &film[film.len() - 1];
    board.offer_close("foot", false);
    let town_alone = next(&mut board);
    board.offer_close("foot", true);
    let unit = apart(both, &town_alone);
    assert!(unit > 200, "{unit} pixels of the unit");
    let town = apart(&film[0], &town_alone);
    assert!(town > 5_000, "{town} pixels of the town");
    // Far off nothing of either shows, and after a while both packs have gone.
    let far = look(&gpu, &mut board, 1.25, 12.);
    (13..47).for_each(|n| drop(look(&gpu, &mut board, 1.25, n as f32)));
    look(&gpu, &mut board, 4., 47.);
    assert_eq!(board.packs_close().len(), 2, "both are asked for again");
    // A map that never had them looks the same from there.
    board.close_ups = false;
    assert_eq!(apart(&far, &look(&gpu, &mut board, 1.25, 12.)), 0);
}

/// The Low setting for slower computers has no finer copies. The page asks what to fetch before the next picture.
#[test]
fn on_low_no_finer_copy_is_fetched_or_drawn() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let good = finer([12_000, 8_000], [1536, 1024]);
    let mut board = country(&gpu, &[HOME], |_| true);
    look(&gpu, &mut board, 4., 1.);
    assert_eq!(board.packs_close(), [CLOSE]);
    board.set_low_quality(&gpu.device, true);
    assert!(board.packs_close().is_empty(), "at once");
    // One that was on its way is dropped, also before the first picture on Low.
    come(&gpu, &mut board, &good, true).unwrap();
    board.set_low_quality(&gpu.device, false);
    assert_eq!(board.packs_close(), [CLOSE], "it was not taken in");
    board.set_low_quality(&gpu.device, true);
    let light = board.work()[0][1];
    look(&gpu, &mut board, 4., 1.);
    assert!(board.packs_close().is_empty());
    board.set_low_quality(&gpu.device, false);
    look(&gpu, &mut board, 4., 1.);
    assert_eq!(board.packs_close(), [CLOSE]);
    come(&gpu, &mut board, &good, true).unwrap();
    settle(&gpu, &mut board);
    assert!(board.work()[0][1] > light + 5_000);
    // One that shows goes with the next picture.
    board.set_low_quality(&gpu.device, true);
    look(&gpu, &mut board, 4., 1.);
    assert!(board.work()[0][1] <= light && board.packs_close().is_empty());
}

/// The player switches between High and Low with a unit and a town that both show their finer copies. No picture on the way is a broken one.
#[test]
fn the_quality_may_change_from_close_by() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    const TOWN: &str = "town-ancient-close";
    let good = finer([12_000, 8_000], [1536, 1024]);
    let open = |low| {
        let mut board = country(&gpu, &[HOME], |_| true);
        board.set_low_quality(&gpu.device, low);
        let city = serde_json::json!([0, [(HOME + 1, 10, 1, 1, "Rome", 1, 1, 0)]]);
        board.update_cities(&city.to_string()).unwrap();
        gpu.packs(&mut board);
        look(&gpu, &mut board, 4., 5.);
        let light = look(&gpu, &mut board, 4., 9.);
        (board, light)
    };
    let come_both = |board: &mut Board| {
        let asks: BTreeSet<_> = board.packs_close().into_iter().collect();
        assert_eq!(asks, [TOWN, CLOSE].map(String::from).into());
        gpu.install(board, &[TOWN.into()]);
        come(&gpu, board, &good, true).unwrap();
    };
    let rest = |board: &mut Board| {
        for _ in 0..200 {
            let picture = look(&gpu, board, 4., 9.);
            if !board.rising() {
                return picture;
            }
        }
        panic!("it never comes to rest");
    };
    let ((mut board, high), (mut other, low)) = (open(false), open(true));
    come_both(&mut board);
    let fine = rest(&mut board);
    assert!(apart(&high, &fine) > 5_000);
    // To Low, and back before the packs are here again.
    board.set_low_quality(&gpu.device, true);
    assert_eq!(apart(&low, &look(&gpu, &mut board, 4., 9.)), 0, "to Low");
    assert!(board.packs_close().is_empty());
    board.set_low_quality(&gpu.device, false);
    assert_eq!(apart(&high, &look(&gpu, &mut board, 4., 9.)), 0, "to High");
    come_both(&mut board);
    assert_eq!(apart(&fine, &rest(&mut board)), 0, "with its packs again");
    // A map that opened on Low has none of the shaders yet: both keep their lighter copies until those are there.
    other.set_low_quality(&gpu.device, false);
    assert!(!other.warmed_close());
    assert_eq!(apart(&high, &look(&gpu, &mut other, 4., 9.)), 0);
    come_both(&mut other);
    // This frame makes the first of them, and each copy comes once its own is there.
    assert_eq!(apart(&high, &look(&gpu, &mut other, 4., 9.)), 0, "too soon");
    assert!(!other.warmed_close());
    assert_eq!(apart(&fine, &rest(&mut other)), 0, "opened on Low");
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

/// Install a single unit pack from an arbitrary folder (supporting optional `material.webp`).
fn install_folder(gpu: &Gpu, board: &mut Board, name: &str, folder: &Path) -> Result<(), String> {
    let files: Files = std::fs::read_dir(folder)
        .map_err(|e| format!("{folder:?}: {e}"))?
        .map(|e| e.unwrap().path())
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(p).unwrap(),
            )
        })
        .collect();
    board.install_pack(&gpu.device, &gpu.queue, name, &files, &|file, size, to| {
        let picture = image::open(folder.join(file))
            .map_err(|e| format!("{file}: {e}"))?
            .to_rgba8();
        if [picture.width(), picture.height()] != size {
            return Err(format!("{file} is not {size:?}"));
        }
        gpu.send(to, &picture);
        Ok(())
    })
}

/// PBR material.webp works on both ordinary and close-up packs within WebGPU's default
/// 16-texture limit, leaves unmarked packs unchanged, produces real metallic specular contrast,
/// and keeps matte cloth bright and clean.
#[test]
fn pbr_material_shades_metal_and_relief_without_changing_unmarked_packs() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (light_folder, mut light_files) = light();
    let paint_path = light_folder.join("paint.webp");
    let paint_img = image::open(&paint_path).unwrap().to_rgba8();
    let [pw, ph] = [paint_img.width(), paint_img.height()];
    // Channel order: R=normal.x, G=normal.y, B=metallic, A=roughness (>= 10 so alpha is never 0).
    let metal_glossy = image::RgbaImage::from_fn(pw, ph, |_, _| image::Rgba([128, 128, 242, 48]));
    let metal_rough = image::RgbaImage::from_fn(pw, ph, |_, _| image::Rgba([128, 128, 242, 230]));
    let bumpy_matte = image::RgbaImage::from_fn(pw, ph, |x, y| {
        let nx = (128. + 65. * (x as f32 * 0.12).sin()).round() as u8;
        let ny = (128. + 65. * (y as f32 * 0.12).cos()).round() as u8;
        image::Rgba([nx, ny, 0, 230])
    });
    let matte_mat = image::RgbaImage::from_fn(pw, ph, |_, _| image::Rgba([128, 128, 0, 230]));

    // 1. Unmarked legacy pack: deterministic & unchanged.
    let mut legacy = country(&gpu, &[HOME], |_| true);
    legacy.close_ups = false;
    stand(&mut legacy, &[HOME], 0., 0., 0.9);
    let legacy_a = look(&gpu, &mut legacy, 2.4, 5.);
    let legacy_b = look(&gpu, &mut legacy, 2.4, 5.);
    assert_eq!(
        apart(&legacy_a, &legacy_b),
        0,
        "unmarked legacy render must be deterministic"
    );

    // 2. Ordinary pack WITH material.webp: verify metallic specular, roughness, normal relief, and clean matte.
    let mut list: serde_json::Value =
        serde_json::from_slice(&light_files["manifest.json"]).unwrap();
    list["material"] = serde_json::json!({"size": [pw, ph]});
    light_files.insert("manifest.json".into(), list.to_string().into_bytes());
    let draw_ordinary = |paint: &image::RgbaImage, mat: &image::RgbaImage| {
        let mut board = country(&gpu, &[HOME], |_| true);
        board.close_ups = false;
        board
            .install_pack(
                &gpu.device,
                &gpu.queue,
                "unit-foot",
                &light_files,
                &|file, size, to| {
                    let img = match file {
                        "paint.webp" => paint,
                        "material.webp" => mat,
                        other => return Err(format!("unexpected file {other}")),
                    };
                    if [img.width(), img.height()] != size {
                        return Err(format!("{file} is not {size:?}"));
                    }
                    gpu.send(to, img);
                    Ok(())
                },
            )
            .unwrap();
        stand(&mut board, &[HOME], 0., 0., 0.9);
        look(&gpu, &mut board, 2.4, 5.)
    };
    let metal_pic = draw_ordinary(&paint_img, &metal_glossy);
    let rough_metal_pic = draw_ordinary(&paint_img, &metal_rough);
    let bumpy_pic = draw_ordinary(&paint_img, &bumpy_matte);
    let matte_pic = draw_ordinary(&paint_img, &matte_mat);
    let diff = apart(&legacy_a, &metal_pic);
    assert!(
        diff > 200,
        "ordinary unit-foot with metallic material.webp must visibly shade differently ({diff} px)"
    );
    let rough_diff = apart(&metal_pic, &rough_metal_pic);
    assert!(
        rough_diff > 100,
        "roughness channel must visibly separate glossy and rough metal ({rough_diff} px)"
    );
    let relief_diff = apart(&matte_pic, &bumpy_pic);
    assert!(
        relief_diff > 100,
        "tangent normal map must visibly perturb dielectric shading ({relief_diff} px)"
    );
    // Flat matte PBR must stay close to legacy brightness with no dark corrupted patches
    // (regression check against alpha-0 RGB-erasure corrupting flat normals).
    let luma = |p: &image::Rgba<u8>| {
        0.299 * f64::from(p[0]) + 0.587 * f64::from(p[1]) + 0.114 * f64::from(p[2])
    };
    let (mut leg_sum, mut mat_sum, mut count, mut dark_corrupt) = (0., 0., 0usize, 0usize);
    for ((l, m), g) in legacy_a
        .pixels()
        .zip(matte_pic.pixels())
        .zip(metal_pic.pixels())
    {
        if (0..3).any(|c| l[c].abs_diff(g[c]) > 6) {
            let (ll, ml) = (luma(l), luma(m));
            leg_sum += ll;
            mat_sum += ml;
            count += 1;
            if ll - ml > 40. {
                dark_corrupt += 1;
            }
        }
    }
    let (legacy_mean, matte_mean) = (leg_sum / count.max(1) as f64, mat_sum / count.max(1) as f64);
    assert!(
        (matte_mean - legacy_mean).abs() < 18. && dark_corrupt == 0,
        "flat matte PBR ({matte_mean:.1}) must stay close to legacy ({legacy_mean:.1}) with 0 dark blotches (found {dark_corrupt})"
    );
    // With uniform bronze albedo (no tunic-vs-hair variance), glossy metal must produce a much
    // brighter specular highlight peak (both absolute and above the body mean) than matte bronze.
    let bronze_paint = image::RgbaImage::from_pixel(pw, ph, image::Rgba([196, 152, 74, 255]));
    let bronze_metal = draw_ordinary(&bronze_paint, &metal_glossy);
    let bronze_matte = draw_ordinary(&bronze_paint, &matte_mat);
    let highlight = |img: &image::RgbaImage| {
        let vals: Vec<f64> = img
            .pixels()
            .zip(bronze_metal.pixels().zip(bronze_matte.pixels()))
            .filter(|(_, (a, b))| (0..3).any(|c| a[c].abs_diff(b[c]) > 6))
            .map(|(p, _)| luma(p))
            .collect();
        let mean = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
        let peak = vals.iter().copied().fold(0., f64::max);
        (mean, peak)
    };
    let (metal_mean, metal_peak) = highlight(&bronze_metal);
    let (matte_mean_b, matte_peak) = highlight(&bronze_matte);
    assert!(
        metal_peak > matte_peak + 30.
            && (metal_peak - metal_mean) > (matte_peak - matte_mean_b) + 30.,
        "glossy bronze metal (peak={metal_peak:.1}, mean={metal_mean:.1}) must show a stronger specular glint than matte bronze (peak={matte_peak:.1}, mean={matte_mean_b:.1})"
    );

    // 3. Close-up pack WITH material.webp (installed via Models::install_close, default WebGPU limits).
    let close_folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop/unit-foot-close");
    let mut close_files: Files = std::fs::read_dir(&close_folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(p).unwrap(),
            )
        })
        .collect();
    let close_paint = image::open(close_folder.join("paint.webp"))
        .unwrap()
        .to_rgba8();
    let [cw, ch] = [close_paint.width(), close_paint.height()];
    let close_mat = image::RgbaImage::from_fn(cw, ch, |x, y| {
        let nx = (128. + 55. * (x as f32 * 0.12).sin()).round() as u8;
        let ny = (128. + 55. * (y as f32 * 0.12).cos()).round() as u8;
        image::Rgba([nx, ny, 242, 56])
    });
    let mut close_legacy = country(&gpu, &[HOME], |_| true);
    stand(&mut close_legacy, &[HOME], 0., 0., 0.9);
    look(&gpu, &mut close_legacy, 4.8, 5.);
    come_from(
        &gpu,
        &mut close_legacy,
        Some(&close_folder),
        &close_files,
        true,
    )
    .unwrap();
    settle(&gpu, &mut close_legacy);
    let close_before = look(&gpu, &mut close_legacy, 4.8, 5.);

    let mut close_list: serde_json::Value =
        serde_json::from_slice(&close_files["manifest.json"]).unwrap();
    close_list["material"] = serde_json::json!({"size": [cw, ch]});
    close_files.insert("manifest.json".into(), close_list.to_string().into_bytes());
    let mut close_pbr = country(&gpu, &[HOME], |_| true);
    stand(&mut close_pbr, &[HOME], 0., 0., 0.9);
    look(&gpu, &mut close_pbr, 4.8, 5.);
    close_pbr
        .install_pack(
            &gpu.device,
            &gpu.queue,
            CLOSE,
            &close_files,
            &|file, size, to| {
                let img = match file {
                    "paint.webp" => &close_paint,
                    "material.webp" => &close_mat,
                    other => return Err(format!("unexpected file {other}")),
                };
                if [img.width(), img.height()] != size {
                    return Err(format!("{file} is not {size:?}"));
                }
                gpu.send(to, img);
                Ok(())
            },
        )
        .unwrap();
    settle(&gpu, &mut close_pbr);
    let close_after = look(&gpu, &mut close_pbr, 4.8, 5.);
    let close_diff = apart(&close_before, &close_after);
    assert!(
        close_diff > 500,
        "close-up unit-foot-close with PBR material.webp must visibly shade differently ({close_diff} px)"
    );
}

/// Growing from light to close-up must never pop at growth start across all 4 material combinations
/// (`legacy`, `close-only`, `both`, `light-only`).
#[test]
fn pbr_material_grows_without_a_pop_in_all_four_combinations() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (light_folder, light_files_orig) = light();
    let light_paint = image::open(light_folder.join("paint.webp"))
        .unwrap()
        .to_rgba8();
    let [lw, lh] = [light_paint.width(), light_paint.height()];
    let light_mat = image::RgbaImage::from_fn(lw, lh, |x, y| {
        let nx = (128. + 45. * (x as f32 * 0.1).sin()).round() as u8;
        let ny = (128. + 45. * (y as f32 * 0.1).cos()).round() as u8;
        image::Rgba([nx, ny, 235, 62])
    });
    let mut light_files_pbr = light_files_orig.clone();
    let mut llist: serde_json::Value =
        serde_json::from_slice(&light_files_pbr["manifest.json"]).unwrap();
    llist["material"] = serde_json::json!({"size": [lw, lh]});
    light_files_pbr.insert("manifest.json".into(), llist.to_string().into_bytes());

    let close_folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop/unit-foot-close");
    let close_files_orig: Files = std::fs::read_dir(&close_folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(p).unwrap(),
            )
        })
        .collect();
    let close_paint = image::open(close_folder.join("paint.webp"))
        .unwrap()
        .to_rgba8();
    let [cw, ch] = [close_paint.width(), close_paint.height()];
    let close_mat = image::RgbaImage::from_fn(cw, ch, |x, y| {
        let nx = (128. + 45. * (x as f32 * 0.1).sin()).round() as u8;
        let ny = (128. + 45. * (y as f32 * 0.1).cos()).round() as u8;
        image::Rgba([nx, ny, 235, 62])
    });
    let mut close_files_pbr = close_files_orig.clone();
    let mut clist: serde_json::Value =
        serde_json::from_slice(&close_files_pbr["manifest.json"]).unwrap();
    clist["material"] = serde_json::json!({"size": [cw, ch]});
    close_files_pbr.insert("manifest.json".into(), clist.to_string().into_bytes());

    let install_mem = |board: &mut Board,
                       name: &str,
                       files: &Files,
                       paint: &image::RgbaImage,
                       mat: Option<&image::RgbaImage>| {
        board
            .install_pack(&gpu.device, &gpu.queue, name, files, &|file, size, to| {
                let img = match file {
                    "paint.webp" => paint,
                    "material.webp" => mat.ok_or("unexpected material.webp")?,
                    other => return Err(format!("unexpected file {other}")),
                };
                if [img.width(), img.height()] != size {
                    return Err(format!("{file} is not {size:?}"));
                }
                gpu.send(to, img);
                Ok(())
            })
            .unwrap();
    };

    for (tag, light_has_pbr, close_has_pbr) in [
        ("legacy", false, false),
        ("close-only", false, true),
        ("both", true, true),
        ("light-only", true, false),
    ] {
        let make = || {
            let mut board = country(&gpu, &[HOME], |_| true);
            if light_has_pbr {
                install_mem(
                    &mut board,
                    "unit-foot",
                    &light_files_pbr,
                    &light_paint,
                    Some(&light_mat),
                );
            }
            stand(&mut board, &[HOME], 0., 0., 0.9);
            look(&gpu, &mut board, 4.8, 5.);
            board
        };
        let plain = make();
        let mut fine = make();
        install_mem(
            &mut fine,
            CLOSE,
            if close_has_pbr {
                &close_files_pbr
            } else {
                &close_files_orig
            },
            &close_paint,
            close_has_pbr.then_some(&close_mat),
        );
        settle(&gpu, &mut fine);
        settle(&gpu, &mut fine);
        // Binary-search the exact zoom where the finer mesh turns on (matching `a_finer_copy_starts_as_the_lighter_one_however_it_moves`).
        let mut boards = [fine, plain];
        let first = turning_point(&gpu, &mut boards, [1.7, 2.2], 0);
        let [mut fine, mut plain] = boards;
        let a = look(&gpu, &mut plain, first[1], 5.);
        let b = look(&gpu, &mut fine, first[1], 5.);
        let more = fine.work()[0][1] as i64 - plain.work()[0][1] as i64;
        assert!(more > 3_000, "{tag}: finer mesh did not turn on ({more})");
        let d = apart(&a, &b);
        let c = crowded(&a, &b);
        println!(
            "{tag} growth start zoom={:.4}: more={more} apart={d} crowded={c}",
            first[1]
        );
        assert!(
            d <= 25 && c <= 24,
            "{tag} at growth start zoom={:.4}: apart={d} (>25) or crowded={c} (>24)",
            first[1]
        );
    }
}

/// Visual comparison helper: renders BEFORE (legacy clay) vs AFTER (with material.webp) at 1.25x, 2.4x, 4.8x
/// and growth-start pairs across all 4 combinations into `LEGATUM_PBR_OUT`.
#[test]
#[ignore = "draws pictures"]
fn pbr_material_comparison() {
    let gpu = gpu().unwrap();
    let out = PathBuf::from(std::env::var_os("LEGATUM_PBR_OUT").unwrap());
    let light_pbr = PathBuf::from(std::env::var_os("LEGATUM_PBR_LIGHT").unwrap());
    let close_pbr = PathBuf::from(std::env::var_os("LEGATUM_PBR_CLOSE").unwrap());
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop");
    std::fs::create_dir_all(&out).unwrap();

    for (tag, use_pbr) in [("before", false), ("after", true)] {
        let mut board = country(&gpu, &[HOME], |_| true);
        if use_pbr {
            install_folder(&gpu, &mut board, "unit-foot", &light_pbr).unwrap();
        }
        stand(&mut board, &[HOME], 0., 0., 0.9);
        look(&gpu, &mut board, 4.8, 5.);
        if use_pbr {
            install_folder(&gpu, &mut board, CLOSE, &close_pbr).unwrap();
        } else {
            install_folder(&gpu, &mut board, CLOSE, &assets.join("unit-foot-close")).unwrap();
        }
        settle(&gpu, &mut board);
        settle(&gpu, &mut board);

        let [x, y] = middle(HOME);
        for (side, turn) in [("front", 0.9), ("rear", 0.9 + std::f32::consts::PI)] {
            stand(&mut board, &[HOME], 0., 0., turn);
            for (zoom, label, close_ups) in [
                (1.25_f32, "1.25x", false),
                (2.4_f32, "2.4x", true),
                (4.8_f32, "4.8x", true),
            ] {
                board.close_ups = close_ups;
                let aim_y = if zoom > 3. { y - 22. } else { y - 14. };
                if close_ups {
                    board
                        .set_view([x, aim_y], zoom, 50., 0., [400., 380.])
                        .unwrap();
                    // Re-install close pack if switching from false->true dropped it.
                    drop(gpu.picture_at(&mut board, [800, 760], 5.));
                    if !board.packs_close().is_empty() {
                        if use_pbr {
                            install_folder(&gpu, &mut board, CLOSE, &close_pbr).unwrap();
                        } else {
                            install_folder(
                                &gpu,
                                &mut board,
                                CLOSE,
                                &assets.join("unit-foot-close"),
                            )
                            .unwrap();
                        }
                    }
                    for n in 0..40 {
                        drop(gpu.picture_at(&mut board, [800, 760], 5. + n as f32 / 30.));
                        if !board.rising() && n > 2 {
                            break;
                        }
                    }
                } else {
                    board
                        .set_view([x, aim_y], zoom, 50., 0., [400., 380.])
                        .unwrap();
                    for n in 0..3 {
                        drop(gpu.picture_at(&mut board, [800, 760], 5. + n as f32 / 60.));
                    }
                }
                let pic = gpu.picture_at(&mut board, [800, 760], 5.);
                pic.save(out.join(format!("{tag}-{side}-{label}.png")))
                    .unwrap();
            }
        }
        // Also report draw work for cost measurement.
        board.close_ups = true;
        board
            .set_view([x, y - 14.], 4.8, 50., 0., [400., 380.])
            .unwrap();
        drop(gpu.picture_at(&mut board, [800, 760], 5.));
        println!("{tag} 4.8x work: {:?}", board.work());
    }

    // Save growth-start comparison frames across all 4 combinations (`legacy`, `close-only`, `both`, `light-only`).
    for (tag, l, c) in [
        ("legacy", None, assets.join("unit-foot-close")),
        ("close-only", None, close_pbr.clone()),
        ("both", Some(light_pbr.clone()), close_pbr.clone()),
        (
            "light-only",
            Some(light_pbr),
            assets.join("unit-foot-close"),
        ),
    ] {
        let make = || {
            let mut board = country(&gpu, &[HOME], |_| true);
            if let Some(l) = &l {
                install_folder(&gpu, &mut board, "unit-foot", l).unwrap();
            }
            stand(&mut board, &[HOME], 0., 0., 0.9);
            look(&gpu, &mut board, 4.8, 5.);
            board
        };
        let plain = make();
        let mut fine = make();
        install_folder(&gpu, &mut fine, CLOSE, &c).unwrap();
        settle(&gpu, &mut fine);
        settle(&gpu, &mut fine);
        let mut boards = [fine, plain];
        let first = turning_point(&gpu, &mut boards, [1.7, 2.2], 0);
        let [mut fine, mut plain] = boards;
        let a = look(&gpu, &mut plain, first[1], 5.);
        let b = look(&gpu, &mut fine, first[1], 5.);
        let more = fine.work()[0][1] as i64 - plain.work()[0][1] as i64;
        println!(
            "growth {tag} {:.4}: more={more} apart={} crowded={}",
            first[1],
            apart(&a, &b),
            crowded(&a, &b)
        );
        a.save(out.join(format!("growth-{tag}-plain.png"))).unwrap();
        b.save(out.join(format!("growth-{tag}-fine.png"))).unwrap();
    }
}
