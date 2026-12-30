//! While nothing but the clock changes a frame draws only what moves (`board/stir.rs`). None of that may ever show: beside
//! each board here goes one that draws every frame whole, and nobody could tell the two apart.
use super::*;

const SCREEN: [f32; 2] = [720., 450.];

/// Two boards of one game, of which the second draws every frame whole. Then by how much any pixel of the two was ever apart, of
/// 255, and how many in one frame.
struct Pair([Board; 2], [u32; 2]);

impl Pair {
    fn new(gpu: &Gpu, open: impl Fn(&Gpu) -> Board) -> Self {
        let mut boards = [open(gpu), open(gpu)];
        boards[1].redraw_whole();
        Self(boards, [0; 2])
    }

    fn both(&mut self, change: impl Fn(&mut Board)) {
        self.0.iter_mut().for_each(change);
    }

    fn look(&mut self, [x, y, zoom, lean, turn]: [f32; 5]) {
        self.both(|b| {
            b.set_view([x, y], zoom, lean, turn, SCREEN).unwrap();
        });
    }

    /// The next frame of both, and how much of it the first drew.
    fn frame(&mut self, gpu: &Gpu, density: f32, seconds: f32, of: &str) -> f32 {
        let size = SCREEN.map(|v| (v * density) as u32);
        let [kept, whole] = (self.0.each_mut()).map(|b| gpu.picture_at(b, size, seconds));
        // A square may keep what the sway of something far off would change by less than anyone could see.
        let (mut most, mut out) = (0, 0);
        for (a, b) in whole.pixels().zip(kept.pixels()).filter(|(a, b)| a != b) {
            out += 1;
            most = most.max((0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap());
        }
        if let (true, Ok(folder)) = (out > 0, std::env::var("LEGATUM_OUT")) {
            kept.save(format!("{folder}/kept.png")).unwrap();
            whole.save(format!("{folder}/whole.png")).unwrap();
        }
        self.1 = [self.1[0].max(most.into()), self.1[1].max(out)];
        let all = size[0] * size[1];
        assert!(
            most <= 2 && out <= all / 10_000,
            "{of} at {seconds}: {out} pixels, by {most}"
        );
        assert_eq!(self.0[1].redrawn(), 1.);
        self.0[0].redrawn()
    }

    /// Some frames of a still view. Returns how much of the last was drawn.
    fn rest(&mut self, gpu: &Gpu, density: f32, from: f32, of: &str) -> f32 {
        assert_eq!(self.frame(gpu, density, from, of), 1., "{of}: new");
        let kept = self.frame(gpu, density, from + 0.125, of);
        assert_eq!(kept, 1., "{of}: the one that is kept");
        let steps = [0.25, 0.375, 0.5, 1.7, 4.3];
        let drawn = steps.map(|k| self.frame(gpu, density, from + k, of));
        assert!(drawn.iter().all(|&d| d < 1.), "{of}: {drawn:?}");
        drawn[4]
    }
}

/// The poses of units that rest, or stand in the middle of a clip.
fn poses(units: &[(i32, f32, f32)]) -> Vec<f32> {
    let row = |(k, &(home, clip, share)): (usize, &(i32, f32, f32))| {
        let [x, y] = middle(home);
        [
            k as f32,
            home as f32,
            x,
            y,
            0.8,
            0.,
            clip,
            share,
            1.,
            0.,
            0.,
            x + 9.,
            y,
            x,
            y,
            0.,
            0.,
        ]
    };
    units.iter().enumerate().flat_map(row).collect()
}

/// Every kind of land with something of all that moves by itself on it, and the hexes its units stand on. The rest of the
/// land is only remembered and keeps still, so that a frame has much to leave as it is.
fn busy(gpu: &Gpu) -> (Board, Vec<(i32, f32, f32)>) {
    let known = land(|_| false).1;
    let on = |terrain: &str, count: usize| {
        let of = |&i: &i32| known[i as usize] && TERRAINS[(i * 5 % 9) as usize] == terrain;
        // From the middle of the map outwards.
        let mut list: Vec<_> = (0..SIZE[0] * SIZE[1]).filter(of).collect();
        let away = |i: &i32| (middle(*i)[0] - 380.).hypot(middle(*i)[1] - 240.);
        list.sort_by(|a, b| away(a).total_cmp(&away(b)));
        list.truncate(count);
        list
    };
    let (plains, grass, sea) = (on("Plains", 3), on("Grassland", 3), on("Coast", 2));
    let (tundra, desert, wood) = (on("Tundra", 2), on("Desert", 2), on("Forest", 1));
    let live = [&plains, &grass, &sea, &tundra, &desert, &wood];
    let live: Vec<i32> = live.into_iter().flatten().copied().collect();
    let packet = land(|i| live.contains(&i)).0;
    let mut board = small_board(gpu, &packet, shores(&known, 4., [0; 4]));
    let work = |tile: i32, kind: &str, pillaged: bool| serde_json::json!({"tile": tile, "kind": kind, "upgraded": false, "pillaged": pillaged});
    let mut works = vec![
        work(plains[0], "Farm", false),
        work(plains[1], "Farm", false),
        work(grass[0], "Farm", false),
        work(grass[1], "Mine", false),
        work(tundra[1], "Mine", true),
    ];
    works.sort_by_key(|w| w["tile"].as_i64());
    let works = serde_json::json!([0, works]).to_string();
    board.update_improvements(&works).unwrap();
    let mut sites = [(tundra[0], "Camp"), (desert[0], "Ruin")];
    sites.sort_unstable();
    let sites = sites.map(|(tile, kind)| serde_json::json!({"tile": tile, "kind": kind}));
    let sites = serde_json::json!([0, sites]).to_string();
    board.update_sites(&sites).unwrap();
    // A burning town.
    let cities = serde_json::json!([0, [[plains[2], 7, 2, 3, "Sparta", 0, 0, 3]]]);
    board.update_cities(&cities.to_string()).unwrap();
    let unit = |id: i32, kind: &str| serde_json::json!({"id": id, "kind": kind, "color": [20, 80, 100, 255]});
    let units = ["Spearman", "Horseman", "Bomber", "Spearman", "Horseman"];
    let units: Vec<_> = (0..)
        .zip(units)
        .map(|(k, kind)| unit(k + 1, kind))
        .collect();
    let units = serde_json::json!([0, units]).to_string();
    board.update_units(&units).unwrap();
    board
        .update_fish(&serde_json::json!([0, [sea[0].min(sea[1]), sea[0].max(sea[1])]]).to_string())
        .unwrap();
    gpu.packs(&mut board);
    let stand = vec![
        (plains[0], 0., 0.),
        (grass[1], 0., 0.),
        (grass[2], 0., 0.),
        (sea[0], 0., 0.),
        // In the middle of a blow, on a stopped page.
        (desert[1], 2., 0.4),
    ];
    assert_eq!(board.pose_units(&poses(&stand)).len(), 5);
    (board, stand)
}

#[test]
fn a_still_view_shows_what_a_whole_frame_does() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut pair = Pair::new(&gpu, |gpu| busy(gpu).0);
    // From high above, from low down, close by, and from far off with both densities.
    let views = [
        ([380., 240., 1.25, 50., 0.], 2., 0.9),
        ([380., 240., 1.25, 90., 0.], 1., 0.9),
        ([330., 260., 2.4, 20., 30.], 1., 0.9),
        ([420., 200., 2.4, 50., 0.], 2., 0.9),
        ([380., 240., 0.6, 35., 200.], 1., 0.9),
    ];
    for (view, density, most) in views {
        pair.look(view);
        let drawn = pair.rest(&gpu, density, 2.5, &format!("{view:?}"));
        println!("{view:?}: {:.0}% drawn", 100. * drawn);
        // Or too little is left as it was to tell anything by.
        assert!(drawn < most, "{view:?}: {drawn}");
    }
}

/// Whatever changes but the clock, the next frame is whole, and so is the one after, which is kept.
#[test]
fn a_change_draws_the_whole_frame() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut stand = busy(&gpu).1;
    let mut pair = Pair::new(&gpu, |gpu| busy(gpu).0);
    let view = [380., 240., 1.25, 50., 0.];
    pair.look(view);
    pair.rest(&gpu, 1., 2.5, "at first");
    // The page places its units before every frame. The same places are no change.
    let same = poses(&stand);
    pair.both(|b| {
        b.pose_units(&same);
    });
    assert!(pair.frame(&gpu, 1., 7., "in their places") < 1.);
    stand[0].1 = 2.;
    stand[0].2 = 0.3;
    let moved = poses(&stand);
    pair.both(|b| {
        b.pose_units(&moved);
    });
    pair.rest(&gpu, 1., 8., "a unit strikes");
    pair.look([381., 240., 1.25, 50., 0.]);
    pair.rest(&gpu, 1., 14., "the view goes on");
    pair.rest(&gpu, 2., 20., "another size");
    let page = image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 20, 20, 120]));
    pair.both(|b| {
        let (d, q) = (&gpu.device, &gpu.queue);
        b.install_page(d, q, [8; 2], [300., 180.], [160.; 2], |to| {
            gpu.send(to, &page)
        })
        .unwrap();
    });
    pair.rest(&gpu, 1., 26., "new marks");
    pair.both(|b| b.update_sites("[0, []]").unwrap());
    pair.rest(&gpu, 1., 32., "the ruin and the camp are gone");
    // The page's clock stands still where the player wants less motion.
    for _ in 0..3 {
        assert_eq!(pair.frame(&gpu, 1., 0., "a stopped clock"), 1.);
    }
}

/// Caravans go along their road, come to its end and set off anew.
#[test]
fn a_still_view_follows_the_caravans() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let from = 4 * SIZE[0] + 3;
    let path: Vec<i32> = (from..from + 5).collect();
    let mut pair = Pair::new(&gpu, |gpu| {
        let count = (SIZE[0] * SIZE[1]) as usize;
        let tiles = vec![("Plains", true, 0); count];
        let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles});
        let shore = ([460, 280], [248, 0, 160, 0].repeat(460 * 280));
        let mut board = bare_board(gpu, &land.to_string(), shore);
        let mut roads = vec![0u8; count];
        for &t in &path {
            roads[t as usize] = u8::from(t < from + 4) | u8::from(t > from) << 3;
        }
        board.update_roads(&roads).unwrap();
        let row = serde_json::json!([0, [{"path": path, "load": 1, "era": 3}]]);
        board.update_caravans(&row.to_string()).unwrap();
        gpu.install(&mut board, &["caravans".to_string()]);
        board
    });
    let [x, y] = middle(from + 2);
    pair.look([x, y, 1.25, 50., 0.]);
    let mut least = 1_f32;
    let mut most = 0_f32;
    for k in 0..90 {
        let drawn = pair.frame(&gpu, 1., 1. + k as f32 / 8. * 5., "a caravan");
        if k > 1 {
            (least, most) = (least.min(drawn), most.max(drawn));
        }
    }
    println!("{least} to {most} drawn");
    assert!(least < 0.05 && most > 0.005 && most < 0.5, "{least} {most}");
}

/// The same for a whole game, in each of its views: `LEGATUM_BOARD` is a folder of its packets.
#[test]
#[ignore = "needs a folder of packets"]
fn a_still_view_of_a_game_shows_what_a_whole_frame_does() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let mut pair = Pair::new(&gpu, |gpu| packets(gpu, &folder));
    for (name, view) in views(&folder) {
        pair.look(view);
        let drawn = pair.rest(&gpu, 2., 2.5, &name);
        println!("{name}: {:.0}% drawn", 100. * drawn);
    }
    println!(
        "at most {} of 255 apart, in {} pixels",
        pair.1[0], pair.1[1]
    );
}

/// How long an idle frame of that game takes, on a plain screen and a sharp one, drawn whole and with the last one kept.
#[test]
#[ignore = "takes a quiet machine"]
fn a_still_view_of_a_game_timed() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let (d, q) = (&gpu.device, &gpu.queue);
    let mut pair = Pair::new(&gpu, |gpu| packets(gpu, &folder));
    for (name, [x, y, zoom, lean, turn]) in views(&folder) {
        for density in [1_u32, 2] {
            let size = [1440 * density, 900 * density];
            let target = gpu.target(size).create_view(&Default::default());
            let mut times = [vec![], vec![]];
            // By turns, so that whatever else slows the chip slows both.
            for round in 0..4 {
                for k in [round % 2, 1 - round % 2] {
                    let board = &mut pair.0[k];
                    let view = board.set_view([x, y], zoom, lean, turn, [1440., 900.]);
                    view.unwrap();
                    while board.paint_ground(d, q, size, 1.) {}
                    for n in 0..12 {
                        let start = Instant::now();
                        board.draw(d, q, &target, size, 1. + round as f32 * 9. + n as f32 / 8.);
                        let sent = start.elapsed();
                        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
                        // The first frames settle, or are drawn whole to be kept.
                        if n > 3 {
                            let all = [sent, start.elapsed()];
                            times[k].push(all.map(|t| t.as_secs_f64() * 1000.));
                        }
                    }
                }
            }
            let [kept, whole] = times.map(|mut t| {
                t.sort_by(|a, b| a[1].total_cmp(&b[1]));
                t[t.len() / 2]
            });
            println!(
                "{name} at {size:?}: whole {:.1} ms, kept {:.1} ms, {:.0}% less, of it {:.1} and {:.1} on the processor, {:.0}% drawn",
                whole[1],
                kept[1],
                100. * (1. - kept[1] / whole[1]),
                whole[0],
                kept[0],
                100. * pair.0[0].redrawn(),
            );
        }
    }
}
