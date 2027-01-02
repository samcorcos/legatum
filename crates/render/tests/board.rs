//! The tabletop, drawn off screen from its packets.
use legatum_render::{Board, board::packets::FORMAT};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wgpu::{Device, Extent3d, Queue, TexelCopyTextureInfo, Texture, TextureFormat, TextureUsages};

#[path = "board/close_units.rs"]
mod close_units;
#[path = "board/coasts.rs"]
mod coasts;
#[path = "board/ranges.rs"]
mod ranges;
#[path = "board/settling.rs"]
mod settling;
#[path = "board/skyline.rs"]
mod skyline;
#[path = "board/warming.rs"]
mod warming;

struct Gpu {
    device: Device,
    queue: Queue,
}

fn gpu() -> Option<Gpu> {
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
    // A browser's own limits, so that nothing here passes that would fail there.
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
    device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("{e}")));
    Some(Gpu { device, queue })
}

/// A pack's picture, unpacked once for all the boards of all the tests: that takes longer than anything else in them.
fn sheet(path: PathBuf) -> Arc<OnceLock<image::RgbaImage>> {
    static SHEETS: Mutex<BTreeMap<PathBuf, Arc<OnceLock<image::RgbaImage>>>> =
        Mutex::new(BTreeMap::new());
    SHEETS.lock().unwrap().entry(path).or_default().clone()
}

fn unit_scale(pack: &str) -> f32 {
    let sizes: BTreeMap<String, f32> =
        serde_json::from_str(include_str!("../unitScale.json")).unwrap();
    sizes[pack]
}

fn app() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../app/public")
}

impl Gpu {
    fn send(&self, to: TexelCopyTextureInfo, image: &image::RgbaImage) {
        let [width, height] = [image.width(), image.height()];
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: None,
        };
        self.queue.write_texture(
            to,
            image,
            layout,
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    /// The 2D map's own paintings, installed by name (decoded once per process via `sheet`).
    fn grounds(&self, board: &mut Board) {
        for (name, file) in [
            ("Plains", "plains/texture-1024.webp"),
            ("Grassland", "grassland/texture-variety-1024.webp"),
            ("Desert", "desert/texture-variety-1024.webp"),
            ("Tundra", "tundra/texture-1024.webp"),
        ] {
            let path = app().join("terrain/ground").join(file);
            let cached = sheet(path.clone());
            let tile = cached.get_or_init(|| image::open(&path).unwrap().to_rgba8());
            board
                .install_ground(&self.device, &self.queue, name, |to| self.send(to, tile))
                .unwrap();
        }
    }

    fn packs(&self, board: &mut Board) {
        self.install(board, &board.packs_wanted());
    }

    /// The finer packs that this view asks for. Only a picture finds out which.
    fn finer(&self, board: &mut Board, size: [u32; 2]) {
        self.picture(board, size);
        self.install(board, &board.packs_close());
    }

    fn install(&self, board: &mut Board, names: &[String]) {
        self.install_with(board, names, &|_| {});
    }

    /// `edit` may change what a pack's manifest says.
    fn install_with(
        &self,
        board: &mut Board,
        names: &[String],
        edit: &dyn Fn(&mut serde_json::Value),
    ) {
        for name in names {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tabletop")
                .join(name);
            let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{name}: {e}"));
            let mut files: BTreeMap<_, _> = entries
                .map(|e| e.unwrap())
                .map(|e| {
                    (
                        e.file_name().into_string().unwrap(),
                        std::fs::read(e.path()).unwrap(),
                    )
                })
                .collect();
            let mut list = serde_json::from_slice(&files["manifest.json"]).unwrap();
            edit(&mut list);
            files.insert("manifest.json".into(), list.to_string().into_bytes());
            board
                .install_pack(
                    &self.device,
                    &self.queue,
                    name,
                    &files,
                    &|file, size, to| {
                        let sheet = sheet(folder.join(file));
                        let picture = sheet.get_or_init(|| {
                            image::open(folder.join(file))
                                .map(|p| p.to_rgba8())
                                .unwrap()
                        });
                        if [picture.width(), picture.height()] != size {
                            return Err(format!("{file} is not {size:?}"));
                        }
                        self.send(to, picture);
                        Ok(())
                    },
                )
                .unwrap();
        }
    }

    fn target(&self, [width, height]: [u32; 2]) -> Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    /// Draw until all the ground in sight is painted, and give back the picture.
    fn picture(&self, board: &mut Board, size: [u32; 2]) -> image::RgbaImage {
        self.picture_at(board, size, 0.)
    }

    fn picture_at(&self, board: &mut Board, size: [u32; 2], seconds: f32) -> image::RgbaImage {
        let target = self.target(size);
        let view = target.create_view(&Default::default());
        let mut batches = 0;
        while board.paint_ground(&self.device, &self.queue, size, seconds) {
            batches += 1;
            assert!(batches < 200, "never painted");
        }
        board.draw(&self.device, &self.queue, &view, size, seconds);
        self.read(&target)
    }

    /// The very next frame, whatever ground is still to be painted.
    fn frame(&self, board: &mut Board, size: [u32; 2]) -> image::RgbaImage {
        let target = self.target(size);
        let view = target.create_view(&Default::default());
        board.draw(&self.device, &self.queue, &view, size, 0.);
        self.read(&target)
    }

    fn read(&self, target: &Texture) -> image::RgbaImage {
        let size = [target.width(), target.height()];
        let row = (size[0] * 4).next_multiple_of(256);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * size[1]),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout,
            },
            target.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = buffer.slice(..).get_mapped_range().unwrap();
        let pixels = bytes
            .chunks_exact(row as usize)
            .flat_map(|r| r[..size[0] as usize * 4].to_vec())
            .collect();
        image::RgbaImage::from_raw(size[0], size[1], pixels).unwrap()
    }
}

/// One seat's packets as a browser sent them: `land`, `cities`, `works` and `units` in JSON, then `shore` (its width and
/// height, then its texels), `roads` and `poses` in bytes.
fn packets(gpu: &Gpu, folder: &Path) -> Board {
    let text = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let bytes = |name: &str| std::fs::read(folder.join(name)).unwrap();
    let (d, q) = (&gpu.device, &gpu.queue);
    let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
    gpu.grounds(&mut board);
    board.update(d, &text("land.json")).unwrap();
    let shore = bytes("shore.bin");
    let word = |i: usize| u32::from_le_bytes(shore[i * 4..i * 4 + 4].try_into().unwrap());
    let size = [word(0), word(1)];
    board
        .update_shores(d, q, size, [0, 0, size[0], size[1]], &shore[8..])
        .unwrap();
    board.update_cities(&text("cities.json")).unwrap();
    board.update_improvements(&text("works.json")).unwrap();
    if folder.join("sites.json").exists() {
        board.update_sites(&text("sites.json")).unwrap();
    }
    if folder.join("landmarks.json").exists() {
        board.update_landmarks(&text("landmarks.json")).unwrap();
    }
    board.update_roads(&bytes("roads.bin")).unwrap();
    if folder.join("caravans.json").exists() {
        board.update_caravans(&text("caravans.json")).unwrap();
    }
    if folder.join("borders.bin").exists() {
        board.update_borders(&bytes("borders.bin")).unwrap();
    }
    board.update_units(&text("units.json")).unwrap();
    gpu.packs(&mut board);
    let poses: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes("poses.bin"));
    println!("{} solid units", board.pose_units(&poses).len());
    board
}

/// The views in a folder's `views.txt`: name, aim, zoom, lean and turn.
fn views(folder: &Path) -> Vec<(String, [f32; 5])> {
    let text = std::fs::read_to_string(folder.join("views.txt")).unwrap();
    let view = |line: &str| {
        let mut words = line.split_whitespace();
        let name = words.next().unwrap().to_string();
        (
            name,
            std::array::from_fn(|_| words.next().unwrap().parse().unwrap()),
        )
    };
    text.lines().map(view).collect()
}

/// How wide, how high and how sharp `LEGATUM_SCREEN` says, or `other`.
fn screen(other: &str) -> [f32; 3] {
    let screen = std::env::var("LEGATUM_SCREEN").unwrap_or(other.into());
    let mut screen = screen.split(' ').map(|n| n.parse().unwrap());
    std::array::from_fn(|_| screen.next().unwrap())
}

/// Draws the packets in the folder `LEGATUM_BOARD`. `LEGATUM_SCREEN` is its screen: how wide, how high and how
/// sharp, "1440 900 2" if it doesn't say. With `LEGATUM_LIGHT=1` each view has a
/// second picture, `-light`, in which towns keep their lighter models from close by.
#[test]
#[ignore = "draws pictures to look at"]
fn pictures() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let [wide, high, density] = screen("1440 900 2");
    let mut board = packets(&gpu, &folder);
    let ways = match std::env::var("LEGATUM_LIGHT") {
        Ok(_) => &[(true, ""), (false, "-light")][..],
        Err(_) => &[(true, "")],
    };
    let size = [wide, high].map(|v| (v * density) as u32);
    for (name, [x, y, zoom, lean, turn]) in views(&folder) {
        board
            .set_view([x, y], zoom, lean, turn, [wide, high])
            .unwrap();
        for &(close_ups, tail) in ways {
            board.close_ups = close_ups;
            gpu.finer(&mut board, size);
            gpu.picture(&mut board, size)
                .save(folder.join(format!("{name}{tail}.png")))
                .unwrap();
        }
    }
}

/// Draws a film's frames from the folder's first view, a quarter of the screen each unless `LEGATUM_SCREEN` says. `film.bin`
/// holds every unit's row for each frame in turn, `LEGATUM_RATE` of them a second, or 60.
#[test]
#[ignore = "draws pictures to look at"]
fn film() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let mut board = packets(&gpu, &folder);
    let (_, [x, y, zoom, lean, turn]) = views(&folder).remove(0);
    let [wide, high, density] = screen("720 450 2");
    let size = [wide, high].map(|v| (v * density) as u32);
    board
        .set_view([x, y], zoom, lean, turn, [wide, high])
        .unwrap();
    gpu.finer(&mut board, size);
    let read = |name: &str| -> Vec<f32> {
        bytemuck::pod_collect_to_vec(&std::fs::read(folder.join(name)).unwrap())
    };
    let rate = std::env::var("LEGATUM_RATE").map_or(60., |r| r.parse().unwrap());
    let still = read("poses.bin").len();
    // Without units it holds one number a frame.
    for (n, rows) in read("film.bin").chunks(still.max(1)).enumerate() {
        board.pose_units(&rows[..still]);
        gpu.picture_at(&mut board, size, n as f32 / rate)
            .save(folder.join(format!("frame-{n:04}.png")))
            .unwrap();
    }
}

/// Draws the frames in which land just found comes out of the fog of war: the hexes named in the folder's `found.json` are
/// unknown at first. Its first view, `LEGATUM_SCREEN` and `LEGATUM_RATE` are as for [`film`].
#[test]
#[ignore = "draws pictures to look at"]
fn found_film() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let mut board = packets(&gpu, &folder);
    let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    let whole = read("land.json");
    let mut old: serde_json::Value = serde_json::from_str(&whole).unwrap();
    for tile in serde_json::from_str::<Vec<usize>>(&read("found.json")).unwrap() {
        old["tiles"][tile] = serde_json::Value::Null;
    }
    old["wonders"] = serde_json::json!([]);
    old["resources"] = serde_json::json!([]);
    let poses: Vec<f32> =
        bytemuck::pod_collect_to_vec(&std::fs::read(folder.join("poses.bin")).unwrap());
    let [wide, high, density] = screen("720 450 2");
    let size = [wide, high].map(|v| (v * density) as u32);
    let rate = std::env::var("LEGATUM_RATE").map_or(60., |r| r.parse().unwrap());
    for (name, [x, y, zoom, lean, turn]) in views(&folder) {
        board.set_view([x, y], zoom, lean, turn, [wide, high]);
        board.update(&gpu.device, &old.to_string()).unwrap();
        board.pose_units(&poses);
        for n in 0..=(rate * 0.8) as usize {
            if n == 1 {
                board.update(&gpu.device, &whole).unwrap();
                board.pose_units(&poses);
            }
            let start = Instant::now();
            let picture = gpu.picture_at(&mut board, size, 1. + n as f32 / rate);
            let easing = if board.painting() { ", easing" } else { "" };
            println!("{name} {n}: {:.1?}{easing}", start.elapsed());
            picture
                .save(folder.join(format!("{name}-{n:04}.png")))
                .unwrap();
        }
    }
}

/// The camera at share `t` of one movement: hold, pan, sweep, zoom, turn, or roam, which is all of them at once.
fn camera(moves: &str, [x, y, zoom, lean]: [f32; 4], t: f32) -> [f32; 5] {
    let swing = (std::f32::consts::TAU * t).sin();
    match moves {
        "pan" => [x - 300. + 600. * t, y, zoom, lean, 0.],
        "sweep" => [
            x + 700. * swing,
            y + 250. * swing,
            zoom,
            lean + 15. * swing,
            0.,
        ],
        "zoom" => [x, y, zoom * 2f32.powf(swing), lean, 0.],
        "turn" => [x, y, zoom, lean, 180. * t],
        "roam" => {
            let swing = |times: f32| (std::f32::consts::TAU * times * t).sin();
            let (x, y) = (x + 500. * swing(5.), y + 200. * swing(7.));
            let zoom = zoom * 2f32.powf(0.8 * swing(6.));
            [x, y, zoom, lean + 25. * swing(8.), 180. * swing(3.)]
        }
        _ => [x, y, zoom, lean, 0.],
    }
}

/// Each frame's work on the processor, then on the graphics card, in milliseconds.
struct Timed(Vec<[f64; 2]>);

impl Timed {
    fn report(mut self, name: &str) {
        let long = |f: &&(usize, [f64; 2])| f.1[0] + f.1[1] > 1000. / 60.;
        let numbered: Vec<_> = self.0.iter().copied().enumerate().collect();
        let long: Vec<_> = numbered
            .iter()
            .filter(long)
            .map(|(n, [a, b])| format!("{n}: {a:.0}+{b:.0}"))
            .take(8)
            .collect();
        let over = |ms: f64| self.0.iter().filter(|[a, b]| a + b > ms).count();
        let counts = [1000. / 60., 25., 50.].map(over);
        self.0
            .sort_by(|a, b| (a[0] + a[1]).total_cmp(&(b[0] + b[1])));
        let at = |p: f64| self.0[((self.0.len() - 1) as f64 * p) as usize];
        let at = [0.5, 0.95, 0.99, 1.]
            .map(at)
            .map(|[a, b]| format!("{:5.1} ({a:.1}+{b:.1})", a + b));
        println!(
            "{name:22} {} | over 16.7, 25, 50 ms: {counts:?} of {} {}",
            at.join(" "),
            self.0.len(),
            long.join(" ")
        );
    }
}

/// Times the packets in `LEGATUM_BOARD`, and the same game after a hex and after a turn, at the size of a full screen.
/// Run it on a quiet machine. `LEGATUM_FRAMES` is how many frames each movement takes, and `LEGATUM_NEXT` holds the
/// packets of the same game a turn later. With `LEGATUM_ROAM` it only roams, for the pass mark in `plans/tabletop.md`.
/// With `LEGATUM_NEAR`, a view as "x y zoom lean", it times that one alone, with the towns' lighter and finer models in turn.
#[test]
#[ignore = "takes a quiet machine"]
fn timings() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let frames = std::env::var("LEGATUM_FRAMES").map_or(300, |n| n.parse().unwrap());
    let gpu = gpu().unwrap();
    let (d, q) = (&gpu.device, &gpu.queue);
    let size = [2880, 1800];
    let target = gpu.target(size).create_view(&Default::default());
    let mut board = packets(&gpu, &folder);
    let run = |board: &mut Board,
               moves: &str,
               view: [f32; 4],
               paced: bool,
               first: &mut dyn FnMut(&mut Board, usize)| {
        let begin = Instant::now();
        let frame = |n: usize| {
            if paced {
                std::thread::sleep(
                    (begin + Duration::from_secs_f64(n as f64 / 60.))
                        .saturating_duration_since(Instant::now()),
                );
            }
            let start = Instant::now();
            first(board, n);
            let [x, y, zoom, lean, turn] = camera(moves, view, n as f32 / frames as f32);
            board
                .set_view([x, y], zoom, lean, turn, [1440., 900.])
                .unwrap();
            board.draw(d, q, &target, size, n as f32 / 60.);
            let sent = Instant::now();
            d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            [sent - start, sent.elapsed()].map(|t| t.as_secs_f64() * 1000.)
        };
        Timed((0..frames).map(frame).collect())
    };
    let nothing = &mut |_: &mut Board, _: usize| ();
    run(&mut board, "hold", [1700., 700., 1.25, 50.], false, nothing).report("opening");
    run(&mut board, "hold", [1700., 700., 1.25, 50.], false, nothing).report("no marks, flat out");
    // The page's marks, as a border every sixth hex: the ground looks for lines that it hides.
    let page = image::RgbaImage::from_fn(2048, 2048, |x, y| {
        let line = x % 240 < 5 || y % 240 < 5;
        image::Rgba(if line { [255, 0, 0, 255] } else { [0; 4] })
    });
    let send = |to: TexelCopyTextureInfo| gpu.send(to, &page);
    board
        .install_page(d, q, [2048; 2], [0.; 2], [3400.; 2], send)
        .unwrap();
    if let Ok(near) = std::env::var("LEGATUM_NEAR") {
        let mut near = near.split(' ').map(|n| n.parse::<f32>().unwrap());
        let view: [f32; 4] = std::array::from_fn(|_| near.next().unwrap());
        for _ in 0..3 {
            for (fine, name) in [(false, "light"), (true, "fine")] {
                board.close_ups = fine;
                board.set_view([view[0], view[1]], view[2], view[3], 0., [1440., 900.]);
                gpu.finer(&mut board, size);
                for moves in ["hold", "pan", "zoom"] {
                    let name = format!("{name} {moves}");
                    run(&mut board, moves, view, true, nothing).report(&name);
                }
                println!("strokes and triangles {:?}", board.work());
            }
        }
        return;
    }
    if std::env::var("LEGATUM_ROAM").is_ok() {
        for _ in 0..3 {
            run(&mut board, "roam", [1700., 700., 1.25, 50.], true, nothing).report("roam");
        }
        return;
    }
    for (name, view) in [
        ("1.25x", [1700., 700., 1.25, 50.]),
        ("0.62x", [1500., 850., 0.62, 50.]),
        ("low", [1700., 700., 1.25, 20.]),
    ] {
        for moves in ["hold", "pan", "zoom", "turn", "sweep", "sweep"] {
            run(&mut board, moves, view, true, nothing).report(&format!("{name} {moves}"));
        }
        run(&mut board, "hold", view, false, nothing).report(&format!("{name} hold, flat out"));
    }
    let text = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
    // The same land with something else to say about every so many of the hexes in sight.
    let land = text("land.json");
    let other = |every: usize, change: fn(&mut serde_json::Value)| {
        let mut land: serde_json::Value = serde_json::from_str(&land).unwrap();
        let tiles = land["tiles"].as_array_mut().unwrap().iter_mut();
        let seen = tiles.filter(|t| t[1] == true).step_by(every);
        seen.for_each(change);
        land.to_string()
    };
    let hex = other(100_000, |t| t[1] = false.into());
    let (turn, much) = (
        other(30, |t| *t = ().into()),
        other(9, |t| t[1] = false.into()),
    );
    let lists = ["cities", "works", "units"].map(|n| text(&format!("{n}.json")));
    let poses: Vec<f32> =
        bytemuck::pod_collect_to_vec(&std::fs::read(folder.join("poses.bin")).unwrap());
    let view = [1700., 700., 1.25, 50.];
    let mut change = |b: &mut Board, n: usize| {
        if n.is_multiple_of(30) {
            b.update(d, if n.is_multiple_of(60) { &hex } else { &land })
                .unwrap();
        }
    };
    run(&mut board, "hold", view, true, &mut change).report("one hex, twice a second");
    if let Ok(next) = std::env::var("LEGATUM_NEXT") {
        let turns = [folder.clone(), PathBuf::from(next)].map(|folder| {
            let text = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
            let bytes = |name: &str| std::fs::read(folder.join(name)).unwrap();
            let lists = ["land", "cities", "works", "units"].map(|n| text(&format!("{n}.json")));
            let poses: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes("poses.bin"));
            (lists, ["roads.bin", "borders.bin"].map(bytes), poses)
        });
        let mut change = |b: &mut Board, n: usize| {
            if n.is_multiple_of(60) {
                let ([land, cities, works, units], [roads, borders], poses) = &turns[n / 60 % 2];
                b.update(d, land).unwrap();
                b.update_cities(cities).unwrap();
                b.update_improvements(works).unwrap();
                b.update_roads(roads).unwrap();
                b.update_borders(borders).unwrap();
                b.update_units(units).unwrap();
                b.pose_units(poses);
            }
        };
        let view = [1278., 1242., 1.25, 50.];
        run(&mut board, "hold", view, true, &mut change).report("a real turn, every second");
    }
    // One hex in thirty comes into sight with a city and a work gone up, and then much more than any turn brings.
    let without = |list: &str, keep: fn(usize) -> bool| {
        let mut list: serde_json::Value = serde_json::from_str(list).unwrap();
        let mut n = 0;
        list[1].as_array_mut().unwrap().retain(|_| {
            n += 1;
            keep(n)
        });
        list.to_string()
    };
    let few = [0, 1].map(|k| without(&lists[k], |n| n != 7));
    let none = [0, 1].map(|k| without(&lists[k], |_| false));
    for (name, land_before, before) in [
        ("a turn, every second", &turn, &few),
        ("every town and work", &much, &none),
    ] {
        let mut change = |b: &mut Board, n: usize| {
            if n.is_multiple_of(60) {
                let now = n % 120 == 60;
                b.update(d, if now { &land } else { land_before }).unwrap();
                b.update_cities(if now { &lists[0] } else { &before[0] })
                    .unwrap();
                b.update_improvements(if now { &lists[1] } else { &before[1] })
                    .unwrap();
                b.update_units(&lists[2]).unwrap();
                b.pose_units(&poses);
            }
        };
        run(&mut board, "hold", view, true, &mut change).report(name);
    }
    let heat = std::env::var("LEGATUM_HEAT").map_or(0, |n| n.parse().unwrap());
    for minute in 0..heat {
        let low = [1700., 700., 1.25, 20.];
        run(&mut board, "turn", low, true, nothing).report(&format!("low turn, again {minute}"));
    }
}

/// Two games that differ only on hexes the seat has not explored look the same: `LEGATUM_BOARD` and `LEGATUM_OTHER` hold
/// the packets a browser sent for each.
#[test]
#[ignore = "needs two games' packets"]
fn games_that_differ_out_of_sight_look_the_same() {
    let folders =
        ["LEGATUM_BOARD", "LEGATUM_OTHER"].map(|name| PathBuf::from(std::env::var(name).unwrap()));
    let gpu = gpu().unwrap();
    let mut boards = folders.each_ref().map(|folder| packets(&gpu, folder));
    for (name, view) in views(&folders[0]) {
        let [one, other] = boards.each_mut().map(|b| see(&gpu, b, view));
        let differ = one
            .pixels()
            .zip(other.pixels())
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(differ, 0, "{name} tells the two games apart");
    }
}

const SIZE: [i32; 2] = [14, 10];
const TERRAINS: [&str; 9] = [
    "Plains",
    "Mountains",
    "Forest",
    "Coast",
    "Hills",
    "Grassland",
    "Tundra",
    "Desert",
    "Forest",
];

fn middle(tile: i32) -> [f32; 2] {
    let (col, row) = (tile % SIZE[0], tile / SIZE[0]);
    [
        (col as f32 + 0.5 * (row & 1) as f32) * 62.353_83,
        row as f32 * 54.,
    ]
}

/// Every kind of land beside every other, with holes the seat has not explored. `live` says what it has in sight.
fn land(live: impl Fn(i32) -> bool) -> (String, Vec<bool>) {
    let known: Vec<bool> = (0..SIZE[0] * SIZE[1])
        .map(|i| i * 7 % 11 > 2 && i % SIZE[0] < 12)
        .collect();
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| known[i as usize].then(|| (TERRAINS[(i * 5 % 9) as usize], live(i), i * 11 % 64)))
        .collect();
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    (packet.to_string(), known)
}

/// How many texels a shore field of the map has.
fn shore_size() -> [u32; 2] {
    [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ]
}

/// A shore field, with `under` on whatever lies deeper than `deep` units in unknown land.
fn shores(known: &[bool], deep: f32, under: [u8; 4]) -> ([u32; 2], Vec<u8>) {
    let size = shore_size();
    let texel = |at: u32| {
        let (x, y) = (
            (at % size[0]) as f32 * 2. - 30.2,
            (at / size[0]) as f32 * 2. - 35.,
        );
        let away = |t: i32| (middle(t)[0] - x).hypot(middle(t)[1] - y);
        let nearest = |want: bool| {
            let tiles = (0..SIZE[0] * SIZE[1]).filter(|&t| known[t as usize] == want);
            tiles.map(away).min_by(f32::total_cmp).unwrap()
        };
        // Rows of sea and land, so that shores run along and into the unknown.
        let inland = (30. * (x * 0.021).sin() + 20. * (y * 0.034).cos()).clamp(-15., 15.);
        // Rivers down the hexes' sides and across them.
        let off = |v: f32, every: f32| ((v / every).round() * every - v).abs();
        let inside = 1.8 - off(x - 31.2, 62.353_83).min(off(y - 40., 162.));
        let river = (128. + 16. * inside.max(-8.)) as u8;
        let real = [(128. + 8. * inland) as u8, river, 90, 58];
        if (nearest(true) - nearest(false)) / 2. > deep {
            under
        } else {
            real
        }
    };
    (size, (0..size[0] * size[1]).flat_map(texel).collect())
}

/// Dry land with a coast across it and no river, and `under` on every texel of a hex the seat does not know, right up to its edge.
fn dry_shores(known: &[bool], under: [u8; 4]) -> ([u32; 2], Vec<u8>) {
    let size = shore_size();
    let texel = |at: u32| {
        let x = 2. * (at % size[0]) as f32 + 1. - 62.353_83 / 2.;
        let y = 2. * (at / size[0]) as f32 + 1. - 36.;
        let away = |t: &i32| (middle(*t)[0] - x).hypot(middle(*t)[1] - y);
        let on = (0..SIZE[0] * SIZE[1])
            .min_by(|a, b| away(a).total_cmp(&away(b)))
            .unwrap();
        let inland = (30. * (x * 0.021).sin() + 20. * (y * 0.034).cos()).clamp(-15., 15.);
        match known[on as usize] {
            true => [(128. + 8. * inland) as u8, 0, 90, 0],
            false => under,
        }
    };
    (size, (0..size[0] * size[1]).flat_map(texel).collect())
}

fn small_board(gpu: &Gpu, land: &str, shore: ([u32; 2], Vec<u8>)) -> Board {
    let mut board = bare_board(gpu, land, shore);
    gpu.packs(&mut board);
    board
}

/// The same without a single model.
fn bare_board(gpu: &Gpu, land: &str, shore: ([u32; 2], Vec<u8>)) -> Board {
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    // As the page does.
    board.warm(&gpu.device, &gpu.queue);
    lay(gpu, board, land, shore)
}

fn lay(gpu: &Gpu, mut board: Board, land: &str, (size, texels): ([u32; 2], Vec<u8>)) -> Board {
    gpu.grounds(&mut board);
    board.update(&gpu.device, land).unwrap();
    board
        .update_shores(
            &gpu.device,
            &gpu.queue,
            size,
            [0, 0, size[0], size[1]],
            &texels,
        )
        .unwrap();
    board
}

/// Straight down, normal and lowest, and from behind.
const VIEWS: [[f32; 5]; 4] = [
    [380., 240., 1.25, 90., 0.],
    [380., 240., 1.25, 50., 0.],
    [380., 240., 2.4, 20., 30.],
    [380., 240., 1.25, 35., 200.],
];

fn see(gpu: &Gpu, board: &mut Board, [x, y, zoom, lean, turn]: [f32; 5]) -> image::RgbaImage {
    board
        .set_view([x, y], zoom, lean, turn, [720., 450.])
        .unwrap();
    gpu.picture(board, [1440, 900])
}

#[test]
fn packs_fetched_ahead_follow_from_what_the_seat_knows() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    let (packet, known) = land(|_| true);
    board.update(&gpu.device, &packet).unwrap();
    assert!(board.packs_ahead().is_empty());
    let spots: Vec<_> = (0..SIZE[0] * SIZE[1])
        .filter(|&t| known[t as usize])
        .collect();
    // A Renaissance town still needs a new pack for its third size. A Medieval
    // town already has every size in the pack it wants now.
    let cities = serde_json::json!([
        0,
        [
            [spots[0], 1, 1, 4, "Rome", 0, 0],
            [spots[1], 3, 1, 3, "Rome", 0, 0],
            [spots[5], 2, 0, 1, null, 0, 0],
        ]
    ]);
    board.update_cities(&cities.to_string()).unwrap();
    assert!(
        board
            .packs_wanted()
            .contains(&"town-medieval-metropolis".to_owned())
    );
    let sites = serde_json::json!([0, [[spots[9], "MaribDam", 2], [spots[12], "Fab18"]]]);
    board.update_landmarks(&sites.to_string()).unwrap();
    assert_eq!(
        board.packs_ahead(),
        [
            "landmark-maribdam",
            "town-ancient-town",
            "town-machine",
            "town-renaissance-city",
        ]
    );
}

/// The page paints a ruin in 2D as long as its solid piece is not here, so the pack comes before the first ruin does.
#[test]
fn the_first_ruin_found_stands_solid_at_once() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    let (packet, known) = land(|_| true);
    board.update(&gpu.device, &packet).unwrap();
    assert!(board.packs_wanted().contains(&"works".into()));
    gpu.packs(&mut board);
    let tile = known.iter().position(|&k| k).unwrap() as u32;
    let sites = serde_json::json!([0, [{"tile": tile, "kind": "Ruin"}]]);
    board.update_sites(&sites.to_string()).unwrap();
    assert_eq!(board.works(), [tile]);
}

/// When another player takes the board, no frame shows the last one's ground or borders: each is what a board that
/// never knew the last player draws.
#[test]
fn another_player_never_sees_the_ground_of_the_last() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (d, q) = (&gpu.device, &gpu.queue);
    let (first, known) = land(|i| i % 3 != 0);
    // The other knows other hexes, and other land on them.
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| (i * 5 % 7 > 2).then(|| (TERRAINS[(i * 2 % 9) as usize], i % 4 != 0, 0)))
        .collect();
    let theirs: Vec<bool> = tiles.iter().map(Option::is_some).collect();
    let next = serde_json::json!({"format": FORMAT, "seat": 1, "size": SIZE, "tiles": tiles, "wonders": []});
    let (size, texels) = shores(&theirs, 4., [128, 0, 0, 0]);
    let own = shores(&known, 4., [128, 0, 0, 0]);
    let mut asks = Board::new(d, TextureFormat::Rgba8Unorm);
    asks.update(d, &first).unwrap();
    let packs = asks.packs_wanted();
    // The last player's borders, which show on a ridge even from behind it.
    let page = image::RgbaImage::from_fn(1024, 1024, |x, y| {
        let line = x % 60 < 6 || y % 60 < 6;
        image::Rgba(if line { [255, 0, 0, 255] } else { [0; 4] })
    });
    for view in VIEWS {
        let mut taken = small_board(&gpu, &first, own.clone());
        let send = |to: TexelCopyTextureInfo| gpu.send(to, &page);
        taken
            .install_page(d, q, [1024; 2], [0.; 2], [1024.; 2], send)
            .unwrap();
        let last = see(&gpu, &mut taken, view);
        let mut fresh = Board::new(d, TextureFormat::Rgba8Unorm);
        gpu.grounds(&mut fresh);
        gpu.install(&mut fresh, &packs);
        let [x, y, zoom, lean, turn] = view;
        fresh
            .set_view([x, y], zoom, lean, turn, [720., 450.])
            .unwrap();
        for step in ["land", "shores", "next"] {
            for board in [&mut taken, &mut fresh] {
                match step {
                    "land" => board.update(d, &next.to_string()).unwrap(),
                    "shores" => board
                        .update_shores(d, q, size, [0, 0, size[0], size[1]], &texels)
                        .unwrap(),
                    _ => (),
                }
            }
            let [a, b] = [&mut taken, &mut fresh].map(|b| gpu.frame(b, [1440, 900]));
            let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
                let far = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| {
                    (0..3).any(|k| a[k].abs_diff(b[k]) > 1)
                };
                a.pixels().zip(b.pixels()).filter(far).count()
            };
            assert_eq!(apart(&a, &b), 0, "{view:?}, first frame after the {step}");
            assert!(
                apart(&a, &last) > 100_000,
                "{view:?}: the players see the same"
            );
        }
    }
}

/// The finer models of a town are asked for only by a near view, and change nothing from further off or without them.
#[test]
fn a_town_shows_more_only_from_close_by() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|_| true);
    let tile = (3 * SIZE[0] + 4..).find(|&t| known[t as usize]).unwrap();
    let mut board = small_board(&gpu, &packet, shores(&known, 4., [128, 0, 0, 0]));
    let city = |walls: u8| serde_json::json!([0, [(tile, 10, 1, 1, "Rome", walls, 1, 0)]]);
    board.update_cities(&city(1).to_string()).unwrap();
    let mut roads = vec![0; known.len()];
    roads[tile as usize] = 1;
    board.update_roads(&roads).unwrap();
    gpu.packs(&mut board);
    let see = |board: &mut Board, zoom: f32| {
        board
            .set_view(middle(tile), zoom, 50., 0., [480., 300.])
            .unwrap();
        let picture = gpu.picture(board, [960, 600]);
        (picture, board.packs_close())
    };
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..3).any(|k| a[k].abs_diff(b[k]) > 8);
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    let (off, asks) = see(&mut board, 1.25);
    assert!(asks.is_empty(), "{asks:?} at play zoom");
    let (near, asks) = see(&mut board, 4.);
    assert_eq!(asks, ["town-ancient-close"]);
    // With the switch for a lower drawing quality the ground stays as it is, too.
    board.close_ups = false;
    let (plain, asks_none) = see(&mut board, 4.);
    assert!(asks_none.is_empty());
    assert!(apart(&near, &plain) > 5_000);
    board.close_ups = true;
    gpu.finer(&mut board, [960, 600]);
    let (fine, asks) = see(&mut board, 4.);
    assert!(asks.is_empty());
    assert!(apart(&near, &fine) > 20_000, "{}", apart(&near, &fine));
    assert_eq!(apart(&off, &see(&mut board, 1.25).0), 0);
    // Nor where play zoom leans, and a town stands far nearer than the middle of the view.
    for lean in [20., 35.] {
        see(&mut board, 4.);
        gpu.finer(&mut board, [960, 600]);
        let pair = [true, false].map(|on| {
            board.close_ups = on;
            let [x, y] = middle(tile);
            (board.set_view([x, y - 150.], 1.25, lean, 0., [480., 300.])).unwrap();
            gpu.picture(&mut board, [960, 600])
        });
        assert_eq!(apart(&pair[0], &pair[1]), 0, "leaning by {lean}");
    }
    board.close_ups = false;
    assert_eq!(apart(&plain, &see(&mut board, 4.).0), 0);
    board.close_ups = true;
    gpu.finer(&mut board, [960, 600]);
    // Walls that come later stand in the near view too.
    board.update_cities(&city(0).to_string()).unwrap();
    let open = see(&mut board, 4.).0;
    assert!(apart(&fine, &open) > 5_000);
    board.update_cities(&city(1).to_string()).unwrap();
    assert_eq!(apart(&fine, &see(&mut board, 4.).0), 0);
}

/// The finer copy of a town starts out of sight behind the lighter one, and comes through it bit by bit as the view nears. A pack
/// that comes late starts there as well, however near the view is.
#[test]
fn a_town_never_changes_all_at_once() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|_| true);
    let tile = (3 * SIZE[0] + 4..).find(|&t| known[t as usize]).unwrap();
    let mut board = small_board(&gpu, &packet, shores(&known, 4., [128, 0, 0, 0]));
    let city = serde_json::json!([0, [(tile, 10, 1, 1, "Rome", 1, 1, 0)]]);
    board.update_cities(&city.to_string()).unwrap();
    gpu.packs(&mut board);
    let size = [960, 600];
    let look = |board: &mut Board, zoom: f32, turn: f32| {
        (board.set_view(middle(tile), zoom, 50., turn, [480., 300.])).unwrap();
    };
    // The share of all pixels that differ, and by how much on the whole.
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far = a.pixels().zip(b.pixels());
        let far = far.map(|(a, b)| (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap());
        far.fold((0, 0), |(n, sum), v| {
            (n + usize::from(v > 12), sum + usize::from(v))
        })
    };
    // Late: the view is near before the pack is here.
    look(&mut board, 4., 0.);
    let light = gpu.picture_at(&mut board, size, 1.);
    let asks = board.packs_close();
    assert_eq!(asks, ["town-ancient-close"]);
    gpu.install(&mut board, &asks);
    let mut last = light.clone();
    let mut steps = vec![];
    let folder = std::env::var("LEGATUM_STEPS").map(PathBuf::from);
    for k in 1..=48 {
        let now = gpu.picture_at(&mut board, size, 1. + k as f32 / 60.);
        if let Ok(folder) = &folder {
            now.save(folder.join(format!("z{k:03}.png"))).unwrap();
        }
        steps.push(apart(&last, &now).1);
        last = now;
    }
    let whole = apart(&light, &last).1;
    let most = *steps.iter().max().unwrap();
    assert!(
        most * 5 < whole,
        "{most} of {whole} in one frame: {steps:?}"
    );
    // Nor is there a frame that stands out among its neighbours.
    for w in steps.windows(5) {
        let beside = (w[0] + w[4]) / 2;
        assert!(w[2] < 2 * beside + whole / 50, "{}: {steps:?}", w[2]);
    }
    // Only its flags still move.
    assert!(steps[47] * 4 < most, "it goes on: {steps:?}");
    // Zoomed in on: nothing shows at the first step, from any side, and no step after it is large.
    let pair = |board: &mut Board, zoom, turn| {
        look(board, zoom, turn);
        // The switch has let go of the pack.
        gpu.finer(board, size);
        let fine = gpu.picture(board, size);
        board.close_ups = false;
        let light = gpu.picture(board, size);
        board.close_ups = true;
        apart(&fine, &light)
    };
    for turn in [0., 70., 200.] {
        let (seen, _) = pair(&mut board, 1.601, turn);
        assert!(seen < 60, "{seen} pixels at the start, turned by {turn}");
    }
    let grown: Vec<_> = (0..=20)
        .map(|k| pair(&mut board, 1.6 + 0.1 * k as f32, 0.).1)
        .collect();
    let whole = *grown.iter().max().unwrap();
    for (k, w) in grown.windows(2).enumerate() {
        assert!(w[1].abs_diff(w[0]) * 4 < whole, "step {k}: {grown:?}");
    }
}

/// A board draws again only while it says that something still rises. The first frame after a finer pack comes shows nothing of it,
/// and on remembered land nothing else moves.
#[test]
fn a_finer_pack_that_comes_late_is_drawn_to_the_end() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // On the page a town is laid out a step a frame.
    for (live, spread) in [(true, true), (false, true), (true, false), (false, false)] {
        let (packet, known) = land(|_| live);
        let tile = (3 * SIZE[0] + 4..).find(|&t| known[t as usize]).unwrap();
        let mut board = small_board(&gpu, &packet, shores(&known, 4., [128, 0, 0, 0]));
        board.spread = spread;
        let city = serde_json::json!([0, [(tile, 10, 1, 1, "Rome", 1, 1, 0)]]);
        board.update_cities(&city.to_string()).unwrap();
        gpu.packs(&mut board);
        (board.set_view(middle(tile), 4., 50., 0., [480., 300.])).unwrap();
        let size = [960, 600];
        // The shaders of the finer copies get ready first, after the first picture.
        gpu.picture_at(&mut board, size, 1.);
        assert!(board.rising() && !board.warmed_close());
        let ready = (0..9).find(|_| {
            gpu.picture_at(&mut board, size, 1.);
            !board.rising()
        });
        assert!(ready.is_some() && board.warmed_close());
        let asks = board.packs_close();
        gpu.install(&mut board, &asks);
        let mut frames = 0;
        let last = loop {
            frames += 1;
            let now = gpu.picture_at(&mut board, size, 1. + frames as f32 / 60.);
            if !board.rising() {
                break now;
            }
            assert!(frames < 90, "it never comes to rest");
        };
        assert!(frames > 20, "it stopped after {frames}, live: {live}");
        if !live {
            let whole = gpu.picture(&mut board, size);
            let far = (last.pixels().zip(whole.pixels()))
                .filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 8))
                .count();
            assert_eq!(far, 0, "it stopped short");
        }
    }
}

/// In a near view the old houses stay until the dust hides them, finer or not, and the new ones are there once it clears, whether the
/// town is new, has grown, or grows as its finer pack comes.
#[test]
fn new_houses_from_close_by_are_there_when_the_dust_clears() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|_| true);
    let tile = (3 * SIZE[0] + 4..).find(|&t| known[t as usize]).unwrap();
    let size = [960, 600];
    let (small, large) = (
        vec![(tile, 10, 1, 1, "Rome", 0, 1, 0)],
        vec![(tile, 10, 2, 1, "Rome", 0, 1, 0)],
    );
    let send = |board: &mut Board, cities: &Vec<_>| {
        (board.update_cities(&serde_json::json!([0, cities]).to_string())).unwrap();
    };
    for (case, before, late) in [
        // Nothing asks for the finer pack before the town is there.
        ("founded", &vec![], true),
        ("grown", &small, false),
        ("grown as the pack comes", &small, true),
    ] {
        // The same with the finer pack and without.
        let [fine, light] = [true, false].map(|close_ups| {
            let mut board = small_board(&gpu, &packet, shores(&known, 4., [128, 0, 0, 0]));
            board.close_ups = close_ups;
            for cities in [&large, before] {
                send(&mut board, cities);
                gpu.packs(&mut board);
            }
            (board.set_view(middle(tile), 4., 50., 0., [480., 300.])).unwrap();
            let close = ["town-ancient-close".to_string()];
            gpu.picture(&mut board, size);
            if !late {
                gpu.install(&mut board, &close);
            }
            // At rest, and seen, before anything comes.
            while board.rising() {
                gpu.picture(&mut board, size);
            }
            let mut frames = vec![gpu.picture(&mut board, size)];
            gpu.picture_at(&mut board, size, 1.);
            let before = board.work()[0];
            let mut gone = vec![];
            send(&mut board, &large);
            for k in 1..=150 {
                if late && k == 20 {
                    assert_eq!(board.packs_close().len(), usize::from(close_ups), "{case}");
                    gpu.install(&mut board, &close);
                }
                let now = gpu.picture_at(&mut board, size, 1. + k as f32 / 60.);
                if k < 8 {
                    let now = board.work()[0];
                    gone.push([0, 1].map(|k| before[k] as i32 - now[k] as i32));
                }
                if [15, 30, 40, 150].contains(&k) {
                    frames.push(now);
                }
            }
            assert!(!board.rising(), "{case}: it never comes to rest");
            (frames, gone)
        });
        // As long as the dust is thin the old houses stand there as they were, finer or not. Only trees make way at once.
        assert_eq!(fine.1, light.1, "{case}");
        let finer = fine.0[4].pixels().zip(light.0[4].pixels());
        let finer = finer.filter(|(a, b)| a != b).count();
        assert!(
            finer > 20_000,
            "{case}: {finer} pixels are finer in the end"
        );
        let [fine, light] = [fine.0, light.0];
        // Where the new houses are, and how much of that looks as it did before they came.
        let apart = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| {
            (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap()
        };
        let new: Vec<_> = (0..size[0] * size[1])
            .map(|i| (i % size[0], i / size[0]))
            .filter(|&(x, y)| apart(light[0].get_pixel(x, y), light[4].get_pixel(x, y)) > 40)
            .collect();
        assert!(new.len() > 2000, "{case}: {} pixels are new", new.len());
        let bare = [2, 3, 4].map(|k| {
            let bare = |&&(x, y): &&(u32, u32)| {
                apart(fine[k].get_pixel(x, y), fine[0].get_pixel(x, y)) <= 24
            };
            new.iter().filter(bare).count() * 100 / new.len()
        });
        eprintln!("{case}: {bare:?}% of it still bare");
        assert!(bare.iter().all(|&v| v < 30), "{case}: {bare:?}");
    }
}

/// Nor do the last player's Walls stand round a town whose own models have yet to come.
#[test]
fn another_player_never_sees_the_walls_of_the_last() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (first, known) = land(|_| true);
    let next = first.replace("\"seat\":0", "\"seat\":1");
    assert_ne!(first, next);
    let tile = (3 * SIZE[0] + 4..).find(|&t| known[t as usize]).unwrap();
    let (size, texels) = shores(&known, 4., [128, 0, 0, 0]);
    let packs = ["town-ancient", "town-walls"].map(String::from);
    let new = || {
        let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
        gpu.grounds(&mut board);
        gpu.install(&mut board, &packs);
        board
    };
    let play = |board: &mut Board, packet: &str, seat: u8, tier: u8, walls: u8, road: u8| {
        board.update(&gpu.device, packet).unwrap();
        let all = [0, 0, size[0], size[1]];
        board
            .update_shores(&gpu.device, &gpu.queue, size, all, &texels)
            .unwrap();
        // The larger one is Classical, whose pack is not here yet.
        let city = (tile, 10, tier, tier + 1, "Switzerland", walls, road, 0);
        let cities = serde_json::json!([seat, [city]]).to_string();
        board.update_cities(&cities).unwrap();
        let mut roads = vec![0; known.len()];
        roads[tile as usize] = road;
        board.update_roads(&roads).unwrap();
        board
            .set_view(middle(tile), 3., 50., 0., [240., 150.])
            .unwrap();
        gpu.picture(board, [480, 300])
    };
    // A small town with the Walls of Constantinople and a road, then a larger one with neither.
    let mut board = new();
    let last = play(&mut board, &first, 0, 0, 9, 1);
    let taken = play(&mut board, &next, 1, 1, 0, 0);
    assert!(board.packs_wanted().contains(&"town-ancient-town".into()));
    let fresh = play(&mut new(), &next, 1, 1, 0, 0);
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..3).any(|k| a[k].abs_diff(b[k]) > 1);
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    assert!(apart(&last, &fresh) > 5000, "no Walls to be seen");
    assert_eq!(apart(&taken, &fresh), 0);
}

/// The natural wonders with ground of their own.
const WONDERS: [&str; 8] = [
    "Uluru",
    "GrandCanyon",
    "VictoriaFalls",
    "MountFuji",
    "GiantsCauseway",
    "IguazuFalls",
    "HaLongBay",
    "GreatBarrierReef",
];

/// Those an empire built, and those it is building: 1 to 3 for how far they are.
const BUILT: [(&str, u8); 16] = [
    ("MaribDam", 0),
    ("GreatLibrary", 0),
    ("GrandCanal", 0),
    ("VenetianArsenal", 0),
    ("BletchleyPark", 0),
    ("Fab18", 0),
    ("SuezCanal", 0),
    ("HighlandParkFordPlant", 0),
    ("KennedySpaceCenter", 0),
    ("YamRelayStation", 0),
    ("MaribDam", 1),
    ("GreatLibrary", 2),
    ("YamRelayStation", 3),
    ("Fab18", 1),
    ("BletchleyPark", 2),
    ("KennedySpaceCenter", 3),
];

/// A wonder the seat only remembers is as pale as any other land it has out of sight, its ground and what stands on it.
#[test]
fn a_remembered_wonder_looks_remembered() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // All on one board, natural ones and built ones, each with a hex or more between it and the next.
    let spots = (0..24).map(|k| (1 + 2 * (k / 6)) * SIZE[0] + 1 + 2 * (k % 6));
    let kinds = WONDERS.map(|name| (name, 0)).into_iter().chain(BUILT);
    let all: Vec<_> = spots.zip(kinds).map(|(t, (n, k))| (t, n, k)).collect();
    assert_eq!(all.len(), WONDERS.len() + BUILT.len());
    let (natural, built) = all.split_at(WONDERS.len());
    let reef = natural
        .iter()
        .find(|w| w.1 == "GreatBarrierReef")
        .unwrap()
        .0;
    let (size, mut texels) = shores(&land(|_| true).1, 4., [0; 4]);
    for (k, texel) in texels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (k as u32 % size[0], k as u32 / size[0]);
        let [a, b] = middle(reef);
        let from = (x as f32 * 2. - 30.2 - a).hypot(y as f32 * 2. - 35. - b);
        *texel = [if from < 30. { 0 } else { 255 }, 0, 0, 0];
    }
    let mut boards = [true, false].map(|live| {
        let ground = |i| if i == reef { "Coast" } else { "Grassland" };
        let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
            .map(|i| (ground(i), live, 0))
            .collect();
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": natural.iter().map(|w| (w.0, w.1)).collect::<Vec<_>>()});
        let mut board = small_board(&gpu, &packet.to_string(), (size, texels.clone()));
        board
            .update_landmarks(&serde_json::json!([0, built]).to_string())
            .unwrap();
        gpu.packs(&mut board);
        assert_eq!(board.landmarks().len(), built.len());
        board
    });
    let [seen, remembered] = boards
        .each_mut()
        .map(|b| see(&gpu, b, [375., 190., 0.95, 60., 0.]));
    // One pixel in nine is plenty, and finding its hex takes the longest.
    let mut pixels: BTreeMap<u32, Vec<[[f32; 3]; 2]>> = BTreeMap::new();
    for (x, y) in (0..450)
        .step_by(3)
        .flat_map(|y| (0..720).step_by(3).map(move |x| (x, y)))
    {
        if let Some((_, tile)) = boards[0].pick([x as f32, y as f32]) {
            let color = |p: &image::RgbaImage| {
                let p = p.get_pixel(2 * x, 2 * y);
                [0, 1, 2].map(|k| f32::from(p[k]) / 255.)
            };
            let both = [&seen, &remembered].map(color);
            pixels.entry(tile).or_default().push(both);
        }
    }
    for (tile, name, stage) in all {
        let own = &pixels[&(tile as u32)];
        assert!(own.len() > 150, "{name} {stage}: {} pixels", own.len());
        // Approximates the combined `washed` base and rolling valley mist on remembered wonders (stronger than `washed` alone).
        let washed = |c: [f32; 3]| {
            let grey = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
            let t = ((grey - 0.35) / 0.27).clamp(0., 1.);
            let own = 0.30 * (1. - t * t * (3. - 2. * t));
            [(0, 0.85), (1, 0.88), (2, 0.90)].map(|(k, mist)| {
                let mist = mist * (1. - own + own * c[k] / grey.max(0.05));
                (0.88 * c[k] + 0.12 * grey) * 0.65 + 0.35 * mist
            })
        };
        let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>();
        let share = |of: &dyn Fn([f32; 3], [f32; 3]) -> bool| {
            own.iter().filter(|[s, r]| of(*s, *r)).count() as f32 / own.len() as f32
        };
        // Contact shade darkens both pictures alike, after the paint is pale, so a place may be pale under any of these.
        let paler = share(&|s, r| {
            let pale = |k: f32| washed(s.map(|v| v / k)).map(|v| v * k);
            [1., 0.85, 0.7].iter().any(|k| far(pale(*k), r) < far(s, r))
        });
        let same = share(&|s, r| far(s, r) < 0.01);
        println!(
            "{name} {stage}: {} pixels, {paler:.3} paler, {same:.4} the same",
            own.len()
        );
        assert!(
            paler > 0.5 && same < 0.005,
            "{name} {stage}: {paler}, {same}"
        );
    }
}

/// Compare the shader's wheel vertices during recoil with the same turn baked into the strike poses.
#[test]
fn a_gun_keeps_its_wheel_angle_through_a_shot() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = app().join("../../assets/tabletop/unit-gun");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let mut pack = legatum_render::board::pack::Pack::read(&files).unwrap();
    if pack.manifest.get("gait").is_some() {
        // Then its wheels are like any others: `a_declared_wheel_turns_by_the_ground_under_it`.
        return;
    }
    let march = pack.manifest["clips"]
        .as_object_mut()
        .unwrap()
        .remove("march")
        .unwrap();
    let rolled = march["stride"].as_f64().unwrap() as f32 / 8.;
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    board.update(&gpu.device, &land.to_string()).unwrap();
    board
        .update_units(r#"[0,[{"id":1,"kind":"FieldCannon","color":[20,80,100,255]}]]"#)
        .unwrap();
    board.set_view([x, y], 2.4, 35., 0., [128., 128.]).unwrap();
    let tile = tile as f32;
    let mut shot = |files: &BTreeMap<_, _>, rolled| {
        board
            .install_pack(&gpu.device, &gpu.queue, "unit-gun", files, &|_, _, to| {
                gpu.send(to, &paint);
                Ok(())
            })
            .unwrap();
        let pose = [
            0., tile, x, y, 0., 0., 2., 0.46, 1., rolled, 0., x, y, x, y, 0., 0.,
        ];
        assert_eq!(board.pose_units(&pose), [1]);
        gpu.picture(&mut board, [256, 256])
    };
    let unturned = shot(&files, 0.);
    let actual = shot(&files, rolled);
    // Without a march clip the shader reads bone 2 straight from the strike.
    // Apply the resting eighth-turn first, then bone 1 (the carriage), to every row.
    let bend = pack.bend.as_mut().unwrap();
    let width = bend.bones as usize * 12;
    let row = march["first"].as_u64().unwrap() + march["count"].as_u64().unwrap() / 8;
    let matrix = |m: &[f32]| {
        let mut a = glam::Mat4::IDENTITY.to_cols_array();
        a[..12].copy_from_slice(&m[..12]);
        glam::Mat4::from_cols_array(&a).transpose()
    };
    let wheel = matrix(&bend.poses[row as usize * width + 24..]);
    for pose in bend.poses.chunks_exact_mut(width) {
        let moved = matrix(&pose[12..]) * wheel;
        pose[24..36].copy_from_slice(&moved.transpose().to_cols_array()[..12]);
    }
    *files.get_mut("manifest.json").unwrap() = serde_json::to_vec(&pack.manifest).unwrap();
    *files.get_mut("poses.f32").unwrap() = bytemuck::cast_slice(&bend.poses).to_vec();
    let expected = shot(&files, 0.);
    // The two reckon the wheel's place in another order, so a colour may round to the next level.
    let changed = |image: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..4).any(|k| a[k].abs_diff(b[k]) > 1);
        actual.pixels().zip(image.pixels()).filter(far).count()
    };
    assert!(changed(&unturned) > 100, "the wheel turn must be visible");
    assert!(
        changed(&expected) < 20,
        "{} pixels differ",
        changed(&expected)
    );
}

/// The gun without a gait has its wheels' rows where other packs say how they stand. As it sets off and as it arrives its crew stand in
/// pose zero all the same, and not in some row of the shot or the fall.
#[test]
fn an_old_gun_sets_off_and_arrives_in_pose_zero() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = app().join("../../assets/tabletop/unit-gun");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let mut pack = legatum_render::board::pack::Pack::read(&files).unwrap();
    let list = pack.manifest.as_object_mut().unwrap();
    list.remove("gait");
    let clips = list["clips"].as_object_mut().unwrap();
    clips.remove("idle");
    // Its crew rested as the mesh is stored, which is also how a march without a gait plants their legs. The pack has another
    // resting pose now (`rests/gunner.py`), so put the old one back. On this march nobody moves, so whatever differs comes from
    // how they stand.
    let march = ["first", "count"].map(|k| clips["march"][k].as_u64().unwrap() as usize);
    let bend = pack.bend.as_mut().unwrap();
    let width = bend.bones as usize * 12;
    for bone in bend.poses[..width].as_chunks_mut::<12>().0 {
        *bone = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
    }
    for row in march[0]..march[0] + march[1] {
        bend.poses.copy_within(..width, row * width);
    }
    files.insert(
        "manifest.json".into(),
        serde_json::to_vec(&pack.manifest).unwrap(),
    );
    files.insert(
        "poses.f32".into(),
        bytemuck::cast_slice(&bend.poses).to_vec(),
    );
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    board.update(&gpu.device, &land.to_string()).unwrap();
    board
        .update_units(r#"[0,[{"id":1,"kind":"FieldCannon","color":[20,80,100,255]}]]"#)
        .unwrap();
    board
        .install_pack(&gpu.device, &gpu.queue, "unit-gun", &files, &|_, _, to| {
            gpu.send(to, &paint);
            Ok(())
        })
        .unwrap();
    board.set_view([x, y], 2.4, 35., 0., [128., 128.]).unwrap();
    let mut shot = |clip, share| {
        let tile = tile as f32;
        let pose = [
            0., tile, x, y, 0., 0., clip, share, 1., 0., 0., x, y, x, y, 0., 0.,
        ];
        assert_eq!(board.pose_units(&pose), [1]);
        gpu.picture(&mut board, [256, 256])
    };
    let [stands, falls, sets_off, leaves, arrives] =
        [(0., 0.), (4., 0.9), (1., 0.), (1., 0.1), (1., 0.95)]
            .map(|(clip, share)| shot(clip, share));
    let changed = |a: &image::RgbaImage| {
        let far = |(a, b): &(&u8, &u8)| a.abs_diff(**b) > 1;
        a.iter().zip(stands.iter()).filter(far).count()
    };
    assert!(changed(&falls) > 1000, "{}", changed(&falls));
    assert_eq!([&sets_off, &leaves, &arrives].map(changed), [0; 3]);
}

/// A pack whose belts are bones rests where its march left it. A shot and a fall start and end there: no belt jumps to its first link.
#[test]
fn a_belt_stays_where_it_stopped_through_a_shot_and_a_fall() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // A box on a wheel that hangs on one bone, as every link of a tank's belt does: rows 1 to 8 its march, then a shot and a fall.
    let folder = app().join("../../assets/tabletop/unit-howitzer");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let mut pack = legatum_render::board::pack::Pack::read(&files).unwrap();
    let bend = pack.bend.as_ref().unwrap();
    let still: Vec<f32> = (0..bend.bones)
        .flat_map(|_| [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.])
        .collect();
    // Bone 2 goes 3 units ahead in its march, and everything rises by 2 in the middle of a shot or a fall.
    let row = |ahead: f32, up: f32| {
        let mut row = still.clone();
        row[2 * 12 + 7] = ahead;
        (row.iter_mut().skip(12 + 11).step_by(12)).for_each(|m| *m = up);
        row
    };
    let march = (0..8).map(|k| row(3. * k as f32 / 8., 0.));
    let clip = || [0., 1., 2., 1., 0.].map(|up| row(0., up));
    let poses: Vec<f32> = std::iter::once(row(0., 0.))
        .chain(march)
        .chain(clip())
        .chain(clip())
        .flatten()
        .collect();
    let list = pack.manifest.as_object_mut().unwrap();
    list.remove("gait");
    list.insert("poses".into(), 19.into());
    list.insert(
        "clips".into(),
        serde_json::json!({"march": {"first": 1, "count": 8, "stride": 8., "loop": true},
            "strike": {"first": 9, "count": 5}, "fall": {"first": 14, "count": 5}}),
    );
    files.insert("manifest.json".into(), serde_json::to_vec(list).unwrap());
    files.insert("poses.f32".into(), bytemuck::cast_slice(&poses).to_vec());
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    board.update(&gpu.device, &land.to_string()).unwrap();
    board
        .update_units(r#"[0,[{"id":1,"kind":"Howitzer","color":[20,80,100,255]}]]"#)
        .unwrap();
    board.set_view([x, y], 2.4, 35., 0., [128., 128.]).unwrap();
    board
        .install_pack(
            &gpu.device,
            &gpu.queue,
            "unit-howitzer",
            &files,
            &|_, _, to| {
                gpu.send(to, &paint);
                Ok(())
            },
        )
        .unwrap();
    let mut shot = |clip: f32, share: f32, rolled: f32| {
        let pose = [
            0.,
            tile as f32,
            x,
            y,
            0.,
            0.,
            clip,
            share,
            1.,
            rolled,
            0.,
            x,
            y,
            x,
            y,
            0.,
            0.,
        ];
        assert_eq!(board.pose_units(&pose), [1]);
        gpu.picture(&mut board, [256, 256])
    };
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..4).any(|k| a[k].abs_diff(b[k]) > 3);
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    for rolled in [3., 13.] {
        let rests = shot(0., 0., rolled);
        assert!(changed(&rests, &shot(0., 0., 0.)) > 100, "the belt has run");
        for clip in [2., 4.] {
            assert_eq!(changed(&rests, &shot(clip, 0., rolled)), 0, "clip {clip}");
            let middle = shot(clip, 0.5, rolled);
            assert!(changed(&rests, &middle) > 300, "clip {clip} plays");
            assert!(
                changed(&middle, &shot(clip, 0.5, 0.)) > 100,
                "clip {clip} keeps the belt"
            );
        }
        assert_eq!(changed(&rests, &shot(2., 1., rolled)), 0);
    }
}

/// The Howitzer's wheels, declared in its list, against the same turn baked into the pose it rests in: rolled along, and turned
/// on the spot, where the two sides go opposite ways.
#[test]
fn a_declared_wheel_turns_by_the_ground_under_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = app().join("../../assets/tabletop/unit-howitzer");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let mut pack = legatum_render::board::pack::Pack::read(&files).unwrap();
    let march = pack.manifest["clips"].as_object_mut().unwrap();
    let march = march.remove("march");
    let bend = pack.bend.as_ref().unwrap();
    if pack.manifest.get("gait").is_none() {
        // One turn in the clip that the pack has instead: its axle is what stays where it is half-way round.
        let march = march.unwrap();
        let half = march["first"].as_u64().unwrap() + march["count"].as_u64().unwrap() / 2;
        let half = &bend.poses[(half as u32 * bend.bones + 2) as usize * 12..][..12];
        let radius = march["stride"].as_f64().unwrap() / std::f64::consts::TAU;
        pack.manifest["gait"] = serde_json::json!({"wheels": [
            {"bone": 2, "axle": [9., half[7] / 2., half[11] / 2.], "radius": radius}]});
    }
    const STEER: f32 = 0.8;
    for wheel in pack.manifest["gait"]["wheels"].as_array_mut().unwrap() {
        wheel["steer"] = STEER.into();
    }
    let wheels: Vec<(usize, [f32; 3], f32)> = (pack.manifest["gait"]["wheels"].as_array().unwrap())
        .iter()
        .map(|w| {
            let number = |v: &serde_json::Value| v.as_f64().unwrap() as f32;
            let axle = std::array::from_fn(|k| number(&w["axle"][k]));
            (
                w["bone"].as_u64().unwrap() as usize,
                axle,
                number(&w["radius"]),
            )
        })
        .collect();
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    board.update(&gpu.device, &land.to_string()).unwrap();
    board
        .update_units(r#"[0,[{"id":1,"kind":"Howitzer","color":[20,80,100,255]}]]"#)
        .unwrap();
    board.set_view([x, y], 2.4, 35., 0., [128., 128.]).unwrap();
    let rest = pack.manifest["base"]["rest"].as_f64().unwrap() as f32;
    let mut shot = |list: &serde_json::Value, poses: &[f32], rolled, more: f32, lean: f32| {
        files.insert("manifest.json".into(), serde_json::to_vec(list).unwrap());
        files.insert("poses.f32".into(), bytemuck::cast_slice(poses).to_vec());
        board
            .install_pack(
                &gpu.device,
                &gpu.queue,
                "unit-howitzer",
                &files,
                &|_, _, to| {
                    gpu.send(to, &paint);
                    Ok(())
                },
            )
            .unwrap();
        let row = [
            0.,
            tile as f32,
            x,
            y,
            rest + more,
            1.,
            0.,
            0.,
            1.,
            rolled * unit_scale("unit-howitzer"), // Distance on the board for this many units of the original pack.
            0.,
            x,
            y,
            x,
            y,
            lean,
            0.,
        ];
        assert_eq!(board.pose_units(&row), [1]);
        gpu.picture(&mut board, [256, 256])
    };
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..4).any(|k| a[k].abs_diff(b[k]) > 3);
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    let mut plain = pack.manifest.clone();
    plain.as_object_mut().unwrap().remove("gait");
    for (rolled, more, lean) in [
        (2.8125, 0., 0.),
        (-7., 0., 0.),
        (0., 0.5, 0.),
        (700., -1., 0.),
        // It leans east out of a corner, a little and a lot.
        (2.8125, 0., 0.03),
        (0., 0.5, -0.09),
    ] {
        let mut baked = bend.poses.clone();
        for &(bone, [far, y, z], radius) in &wheels {
            // A wheel turns a whole number of times in 2048 units.
            let turns = (2048. / (std::f32::consts::TAU * radius)).round();
            let angle = (rolled + (rest + more) * far) * turns * std::f32::consts::TAU / 2048.;
            let (s, c) = angle.sin_cos();
            // The front of the wheel goes the other way.
            let into = (-18. * lean * (rest + more).cos()).clamp(-1., 1.) * 0.5 * STEER;
            let (f, e) = into.sin_cos();
            let spin = glam::Mat4::from_cols_array_2d(&[
                [1., 0., 0., 0.],
                [0., c, -s, 0.],
                [0., s, c, 0.],
                [0., 0., 0., 1.],
            ]);
            let steer = glam::Mat4::from_cols_array_2d(&[
                [e, -f, 0., 0.],
                [f, e, 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., 0., 1.],
            ]);
            let middle = glam::vec3(far, y, z);
            let moved = glam::Mat4::from_translation(middle)
                * steer
                * spin
                * glam::Mat4::from_translation(-middle);
            baked[bone * 12..][..12].copy_from_slice(&moved.transpose().to_cols_array()[..12]);
        }
        let actual = shot(&pack.manifest, &bend.poses, rolled, more, lean);
        let expected = shot(&plain, &baked, rolled, more, lean);
        let unturned = shot(&plain, &bend.poses, rolled, more, lean);
        let [off, seen] = [&expected, &unturned].map(|other| changed(&actual, other));
        assert!(seen > 60, "{rolled} {more}: only {seen} pixels turn");
        assert!(off < 20, "{rolled} {more}: {off} pixels differ");
    }
}

/// The Panzer's hull declared as a track, so that much of its paint runs, against the same pack with the paint of those corners
/// moved: one side runs on by the ground, and back as the piece turns that way.
#[test]
fn a_declared_track_runs_by_the_ground_under_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = app().join("../../assets/tabletop/unit-panzer");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let pack = legatum_render::board::pack::Pack::read(&files).unwrap();
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    board.update(&gpu.device, &land.to_string()).unwrap();
    let unit = r#"[0,[{"id":1,"kind":"Tank","faction":"Germany","color":[20,80,100,255]}]]"#;
    board.update_units(unit).unwrap();
    board.set_view([x, y], 2.4, 35., 0., [128., 128.]).unwrap();
    let (side, link, ahead) = (8., 2., [1. / 64., 1. / 32.]);
    let mut shot = |gait: bool, back: f32, rolled: f32, heading: f32| {
        let mut list = pack.manifest.clone();
        // Its own march would move the hull by the hex with a gait, and by the ground without one.
        list["clips"].as_object_mut().unwrap().remove("march");
        if gait {
            list["gait"] = serde_json::json!({"tracks": [{"bone": 1, "x": side, "link": link, "ahead": ahead}]});
        }
        let mut corners = pack.corners.clone();
        let holds = &pack.bend.as_ref().unwrap().holds;
        for (c, _) in corners
            .iter_mut()
            .zip(holds)
            .filter(|(_, h)| h.bones[0] == 1)
        {
            for (uv, far) in c.uv.iter_mut().zip(ahead) {
                // Past the edge the sheet's last texels go on, there as here.
                *uv = (f32::from(*uv) - back * far * 65535.)
                    .round()
                    .clamp(0., 65535.) as u16;
            }
        }
        files.insert("manifest.json".into(), list.to_string().into_bytes());
        files.insert("mesh.v".into(), bytemuck::cast_slice(&corners).to_vec());
        board
            .install_pack(
                &gpu.device,
                &gpu.queue,
                "unit-panzer",
                &files,
                &|_, _, to| {
                    gpu.send(to, &paint);
                    Ok(())
                },
            )
            .unwrap();
        let row = [
            0.,
            tile as f32,
            x,
            y,
            heading,
            1.,
            0.,
            0.,
            1.,
            rolled * unit_scale("unit-panzer"), // Distance on the board for this many units of the original pack.
            0.,
            x,
            y,
            x,
            y,
            0.,
            0.,
        ];
        assert_eq!(board.pose_units(&row), [1]);
        gpu.picture(&mut board, [256, 256])
    };
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far =
            |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| (0..4).any(|k| a[k].abs_diff(b[k]) > 6);
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    for (rolled, heading) in [(1_f32, 0.), (2048. + 0.5, 0.), (0., 0.125), (3., -0.0625)] {
        let back = ((rolled + heading * side) / link).rem_euclid(1.);
        let actual = shot(true, 0., rolled, heading);
        let [off, seen] = [back, 0.].map(|b| changed(&actual, &shot(false, b, rolled, heading)));
        assert!(seen > 500, "{rolled} {heading}: only {seen} pixels run");
        assert!(
            off * 10 < seen,
            "{rolled} {heading}: {off} of {seen} pixels differ"
        );
    }
}

/// Without an idle clip or a gait, the Barbarian Spearman gets a generated breath. Declaring a gait must
/// suppress that breath even when a bone it would move is named as a foot.
#[test]
fn a_declared_foot_never_breathes() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = app().join("../../assets/tabletop/unit-barbarian-spearman");
    let mut files: BTreeMap<_, _> = ["manifest.json", "mesh.i", "mesh.v", "skin.v", "poses.f32"]
        .map(|name| (name.to_owned(), std::fs::read(folder.join(name)).unwrap()))
        .into();
    let mut list: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    // Start with neither of the shipped declarations, then add only the test gait below.
    list["clips"].as_object_mut().unwrap().remove("idle");
    list.as_object_mut().unwrap().remove("gait");
    // The breath tips pose zero, and how many pixels that changes depends on the pose. Stand him as his mesh
    // does, so that the count below stays the same whatever pose the pack rests in.
    let bones = list["bones"].as_u64().unwrap() as usize;
    let mesh: [f32; 12] = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
    let poses = files.get_mut("poses.f32").unwrap();
    for bone in poses[..bones * 48].as_chunks_mut::<48>().0 {
        bone.copy_from_slice(bytemuck::bytes_of(&mesh));
    }
    let paint = image::open(folder.join("paint.webp")).unwrap().to_rgba8();
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE,
        "tiles": vec![("Plains",true,0);(SIZE[0]*SIZE[1]) as usize], "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    // With no other model, so no plant beside him stirs.
    let mut board = bare_board(&gpu, &land.to_string(), shore);
    board
        .update_units(r#"[0,[{"id":1,"kind":"Spearman","raider":true,"color":[20,80,100,255]}]]"#)
        .unwrap();
    board
        .set_view([x, y - 14.], 2.4, 35., 0., [128., 128.])
        .unwrap();
    let mut shots = |list: &serde_json::Value| {
        files.insert("manifest.json".into(), list.to_string().into_bytes());
        let name = "unit-barbarian-spearman";
        board
            .install_pack(&gpu.device, &gpu.queue, name, &files, &|_, _, to| {
                gpu.send(to, &paint);
                Ok(())
            })
            .unwrap();
        // Standing, and as he sets off and stops, at two moments of a breath.
        [(0., 0.), (1., 0.), (1., 1.)].map(|(clip, share)| {
            [1., 2.4].map(|seconds| {
                let row = [
                    0.,
                    tile as f32,
                    x,
                    y,
                    0.,
                    0.,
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
                ];
                assert_eq!(board.pose_units(&row), [1]);
                gpu.picture_at(&mut board, [256, 256], seconds)
            })
        })
    };
    // These columns and rows show his legs, his boots and the stone.
    let moved = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let on = |x: u32, y: u32| (108..148).contains(&x) && (70..160).contains(&y);
        let far = |(x, y, p): &(u32, u32, &image::Rgba<u8>)| {
            on(*x, *y) && (0..3).any(|k| p[k].abs_diff(b.get_pixel(*x, *y)[k]) > 2)
        };
        a.enumerate_pixels().filter(far).count()
    };
    let breath = shots(&list).map(|[a, b]| moved(&a, &b));
    println!("{breath:?}");
    assert!(breath.iter().all(|n| *n > 500), "he breathes: {breath:?}");
    // Bone 2 is his chest, which the breath tips.
    list["gait"] = serde_json::json!({"cycles": 0.5, "feet": [
        {"bones": [2, 10, 11, 12], "lift": 0, "swing": 0.5},
        {"bones": [16, 17, 18], "lift": 0.5, "swing": 0.5}]});
    let now = shots(&list);
    let still = now.iter().flatten().map(|p| moved(&now[0][0], p));
    assert_eq!(still.max(), Some(0));
}

/// A gleam passes over a ruin's gold while the seat sees it. A remembered one keeps still, and so does every one while the
/// clock stands at 0, as it does when nothing may move.
#[test]
fn a_ruin_gleams_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let [seen, remembered] = [true, false].map(|live| {
        let tiles = vec![("Grassland", live, 0); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        let ruin = serde_json::json!([0, [{"tile": tile, "kind": "Ruin"}]]);
        board.update_sites(&ruin.to_string()).unwrap();
        // Without the grass, which sways.
        gpu.install(&mut board, &["works".into()]);
        assert_eq!(board.works(), [tile as u32]);
        board.set_view([x, y - 20.], 2.4, 50., 0., [360., 240.]).unwrap();
        // One whole round of the gleam.
        let still = gpu.picture(&mut board, [720, 480]);
        let changed = |s: i32| {
            let then = gpu.picture_at(&mut board, [720, 480], 0.5 * s as f32);
            still.pixels().zip(then.pixels()).filter(|(a, b)| a != b).count()
        };
        (1..=14).map(changed).collect::<Vec<_>>()
    });
    println!("{seen:?} {remembered:?}");
    // It comes, and it goes again.
    assert!(seen.iter().any(|&n| n > 300) && seen.iter().filter(|&&n| n < 20).count() > 4);
    assert!(remembered.iter().all(|&n| n == 0), "{remembered:?}");
}

/// Every improvement but the plain Farm has parts that move in sight. A pillaged work keeps still, so does a
/// remembered one, and so does every one while the clock stands at 0, too far off to be seen moving, or out of view.
#[test]
fn a_work_is_worked_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tile = 5 * SIZE[0] + 5;
    let kinds = [
        ("Farm", true),
        ("Pasture", false),
        ("Pasture", true),
        ("Quarry", true),
        ("Mine", true),
        ("LumberMill", false),
        ("OilWell", false),
        ("OilWell", true),
        ("SaltpetreWorks", false),
        ("QuartzMine", false),
        ("FishingBoats", false),
        ("Aquaculture", false),
    ];
    // The inland farm dips a bucket into its well instead of turning a wheel.
    // Three consecutive columns exercise the arc, jetty and loose group.
    let sites = kinds.map(|(kind, upgraded)| (kind, upgraded, kind == "Farm", tile));
    for (kind, upgraded, riverside, tile) in sites.into_iter().chain([
        ("Farm", true, false, tile),
        ("FishingBoats", true, false, tile - 1),
        ("FishingBoats", true, false, tile + 1),
    ]) {
        let [x, y] = middle(tile);
        for (live, pillaged) in [(true, false), (true, true), (false, false)] {
            let mut tiles = vec![("Grassland", live, 0); count as usize];
            if riverside {
                tiles[tile as usize].2 = 1;
                tiles[tile as usize + 1].2 = 8;
            }
            let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
            let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
            let work = serde_json::json!([0, [{"tile": tile, "kind": kind, "upgraded": upgraded, "pillaged": pillaged}]]);
            board.update_improvements(&work.to_string()).unwrap();
            // Without the grass, which sways.
            gpu.install(&mut board, &["works".into()]);
            let mut look = |[x, y, zoom]: [f32; 3], seconds| {
                board.set_view([x, y], zoom, 50., 0., [180., 120.]).unwrap();
                let picture = gpu.picture_at(&mut board, [360, 240], seconds);
                (picture, board.ambient())
            };
            let near = [x, y, 2.];
            let (still, asked) = look(near, 0.);
            assert_eq!(asked, 0, "a stopped clock");
            let busy = live && !pillaged;
            let mut lifts_water = false;
            let changed = [4., 9., 15.].map(|seconds| {
                let (then, asked) = look(near, seconds);
                assert_eq!(asked, if busy { 8 } else { 0 }, "{kind}");
                // Wind changes the light on the crops by less than the pole or wheel
                // moving against the ground.
                if kind == "Farm" && busy {
                    lifts_water |= still
                        .enumerate_pixels()
                        .any(|(x, y, _)| differs(&still, &then, [x, y], 48));
                }
                still
                    .pixels()
                    .zip(then.pixels())
                    .filter(|(a, b)| a != b)
                    .count()
            });
            assert_eq!(lifts_water, busy && kind == "Farm", "riverside {riverside}");
            println!("{kind} {upgraded} {live} {pillaged}: {changed:?}");
            // Some of them rest for a while.
            let most = changed.into_iter().max().unwrap();
            assert!(
                if busy { most > 300 } else { most == 0 },
                "{kind} {changed:?}"
            );
            assert_eq!(look(near, 0.), (still, 0), "as it was");
            assert_eq!(look([x, y, 0.3], 6.).1, 0, "too far off");
            assert_eq!(look([x + 9000., y, 2.4], 6.).1, 0, "out of view");
        }
    }
}

/// A Barbarian Camp in sight has a fire that flickers and asks for the slow clock. A remembered one has a cold hearth, and the
/// fire stands still while the clock stands at 0. Its light never leaves the camp's own hex.
#[test]
fn a_camp_fire_burns_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    for live in [true, false] {
        let tiles = vec![("Grassland", live, 0); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        let camp = serde_json::json!([0, [{"tile": tile, "kind": "Camp"}]]);
        board.update_sites(&camp.to_string()).unwrap();
        // Without the grass, which sways.
        gpu.install(&mut board, &["works".into()]);
        assert_eq!(board.works(), [tile as u32]);
        let mut look = |zoom, seconds| {
            // From straight above: 480 device pixels are 240 of the page's, with the hex in the middle.
            board.set_view([x, y], zoom, 90., 0., [240., 240.]).unwrap();
            (
                gpu.picture_at(&mut board, [480, 480], seconds),
                board.ambient(),
            )
        };
        let (still, asked) = look(2.4, 0.);
        assert_eq!(asked, 0, "a stopped clock");
        // Flames are the only thing here that is bright, and far more red than blue.
        let flame = |p: &&image::Rgba<u8>| p[0] > 215 && p[0] > p[2].saturating_add(90);
        assert_eq!(still.pixels().filter(flame).count() > 20, live);
        for seconds in [2., 5.] {
            let (then, asked) = look(2.4, seconds);
            assert_eq!(asked, if live { 8 } else { 0 });
            let changed = still.enumerate_pixels().zip(then.pixels());
            let changed: Vec<_> = changed.filter(|((.., a), b)| a != b).collect();
            assert!(if live {
                changed.len() > 200
            } else {
                changed.is_empty()
            });
            // Nothing outside the hex changes, 31.2 map units from its middle to each side, with one for the edge.
            for ((px, py, _), _) in changed {
                let [a, b] = [px, py].map(|v| (v as f32 + 0.5 - 240.).abs() / 4.8);
                assert!(a.max(0.5 * a + 0.866 * b) < 32.2, "{px} {py}");
            }
        }
        assert_eq!(look(2.4, 0.), (still, 0), "as it was");
        assert_eq!(look(0.2, 5.).1, 0, "too far off");
    }
}

/// A wood in sight sways and asks for the slow clock. A remembered one keeps still, and so does every one while the clock
/// stands at 0, too far off to be seen moving, or out of view.
#[test]
fn a_wood_sways_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let [x, y] = middle(5 * SIZE[0] + 5);
    for live in [true, false] {
        let tiles = vec![("Forest", live, 0); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = small_board(&gpu, &packet.to_string(), (size, inland.clone()));
        gpu.packs(&mut board);
        let mut look = |[x, y, zoom]: [f32; 3], seconds| {
            board.set_view([x, y], zoom, 50., 0., [180., 120.]).unwrap();
            (
                gpu.picture_at(&mut board, [360, 240], seconds),
                board.ambient(),
            )
        };
        let near = [x, y, 2.4];
        let (still, asked) = look(near, 0.);
        assert_eq!(asked, 0, "a stopped clock");
        for seconds in [3., 6.] {
            let (then, asked) = look(near, seconds);
            assert_eq!(asked, if live { 8 } else { 0 });
            let changed = still.pixels().zip(then.pixels()).filter(|(a, b)| a != b);
            let changed = changed.count();
            assert!(
                if live { changed > 5000 } else { changed == 0 },
                "{changed}"
            );
        }
        assert_eq!(look(near, 0.), (still, 0), "as it was");
        assert_eq!(look([x, y, 0.05], 6.).1, 0, "too far off");
        assert_eq!(look([x + 9000., y, 2.4], 6.).1, 0, "out of view");
    }
}

/// The gust passes over ripe crops as light alone, with no hedges here to sway. Remembered, burnt and distant farms keep still,
/// and so does every one while the clock stands at 0.
#[test]
fn a_gust_crosses_the_crops_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let middle_ = 5 * SIZE[0] + 5;
    let [x, y] = middle(middle_);
    for (live, burnt) in [(true, false), (false, false), (true, true)] {
        let tiles = vec![("Grassland", live, 0); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        let farms: Vec<_> = [middle_ - 1, middle_, middle_ + 1]
            .map(|t| serde_json::json!({"tile": t, "kind": "Farm", "upgraded": false, "pillaged": burnt}))
            .into();
        board
            .update_improvements(&serde_json::json!([0, farms]).to_string())
            .unwrap();
        let mut look = |[x, y, zoom]: [f32; 3], seconds| {
            board.set_view([x, y], zoom, 50., 0., [360., 240.]).unwrap();
            let picture = gpu.picture_at(&mut board, [720, 480], seconds);
            (picture, board.ambient())
        };
        let near = [x, y, 2.4];
        let (still, asked) = look(near, 0.);
        assert_eq!(asked, 0, "a stopped clock");
        let moves = live && !burnt;
        let mut most = 0;
        for k in 1..=6 {
            let (then, asked) = look(near, 2. * k as f32);
            assert_eq!(asked, if moves { 8 } else { 0 });
            let changed: Vec<_> = (still.pixels().zip(then.pixels()))
                .filter(|(a, b)| a != b)
                .collect();
            most = most.max(changed.len());
            for (a, b) in changed {
                let spread = |p: &image::Rgba<u8>| {
                    let [r, g, b, _] = p.0;
                    r.max(g).max(b) - r.min(g).min(b)
                };
                assert!((0..3).all(|i| b.0[i] >= a.0[i]), "only light: {a:?} {b:?}");
                assert!((0..3).all(|i| b.0[i] - a.0[i] < 28), "slight: {a:?} {b:?}");
                assert!(spread(b) <= spread(a) + 3, "no more colour: {a:?} {b:?}");
            }
        }
        println!("{live} {burnt}: {most}");
        assert!(if moves { most > 9000 } else { most == 0 }, "{most}");
        assert_eq!(look(near, 0.), (still, 0), "as it was");
        assert_eq!(look([x, y, 0.1], 6.).1, 0, "too far off");
        assert_eq!(look([x + 9000., y, 2.4], 6.).1, 0, "out of view");
    }
}

/// One plot lies across the line between a plain farm and a watered one, and takes the gust as one: a ripe plot on both
/// sides of the line, and a ploughed one on neither. A ditch keeps still too.
#[test]
fn a_plot_takes_the_gust_whole_across_a_shared_edge() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let tiles = vec![("Grassland", true, 0); count as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let plain = 6 * SIZE[0] + 4;
    let [x, y] = middle(plain);
    // From the middle of the shared edge, in map units: where `CROPS` in crops.wgsl and `toss` put these plots.
    let (ripe, ploughed) = ([[-4., -12.], [4., -12.]], [[-4., 2.], [4., 2.]]);
    // Where the painter bends the lines between plots, too.
    let ditch = [15.375, -3.875];
    for watered in [[false, true], [true, false], [true, true], [false, false]] {
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        let farms: Vec<_> = (0..2)
            .map(|k| serde_json::json!({"tile": plain + k, "kind": "Farm", "upgraded": watered[k as usize], "pillaged": false}))
            .collect();
        board
            .update_improvements(&serde_json::json!([0, farms]).to_string())
            .unwrap();
        // Straight down, 8 pixels to a unit.
        board
            .set_view([x + 31.176_915, y], 4., 90., 0., [360., 240.])
            .unwrap();
        let mut look = |seconds| gpu.picture_at(&mut board, [720, 480], seconds);
        let still = look(0.);
        let films: Vec<_> = (1..=12).map(|k| look(k as f32)).collect();
        // The most a small patch there ever changes.
        let most = |[dx, dy]: [f32; 2]| {
            let patch = (0..25).map(|k| {
                [
                    358. + 8. * dx + (k % 5) as f32,
                    238. + 8. * dy + (k / 5) as f32,
                ]
            });
            let change = |[x, y]: [f32; 2]| {
                let of = |p: &image::RgbaImage| p.get_pixel(x as u32, y as u32).0;
                let changes = films.iter().map(|f| of(f)[1].abs_diff(of(&still)[1]));
                changes.max().unwrap()
            };
            patch.map(change).max().unwrap()
        };
        let [a, b] = ripe.map(most);
        println!(
            "{watered:?}: ripe {a} {b}, ploughed {:?}, ditch {}",
            ploughed.map(most),
            most(ditch)
        );
        assert!(
            a.min(b) >= 8 && a.abs_diff(b) <= 5,
            "ripe, {watered:?}: {a} {b}"
        );
        assert_eq!(ploughed.map(most), [0; 2], "ploughed, {watered:?}");
        assert_eq!(most(ditch), 0, "all of a ditch, {watered:?}");
    }
}

/// The first frame of a find paints its pages while the fog still lies on it, and they are kept.
#[test]
fn a_gust_leaves_a_road_alone_through_a_farm_just_found() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let farm = 6 * SIZE[0] + 4;
    let land = |found: bool| {
        let tile = |i| (i != farm || found).then_some(("Grassland", true, 0));
        let tiles: Vec<_> = (0..count).map(tile).collect();
        serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []})
            .to_string()
    };
    let (size, _) = shores(&(0..count).map(|i| i > 0).collect::<Vec<_>>(), 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let film = |known: bool, road: bool| {
        let mut board = bare_board(&gpu, &land(known), (size, inland.clone()));
        board
            .set_view(middle(farm), 4., 90., 0., [360., 240.])
            .unwrap();
        gpu.picture_at(&mut board, [720, 480], 1.);
        board.update(&gpu.device, &land(true)).unwrap();
        let works = serde_json::json!([0, [{"tile": farm, "kind": "Farm", "upgraded": false, "pillaged": false}]]);
        board.update_improvements(&works.to_string()).unwrap();
        // From the east to the west.
        let mut roads = vec![0; count as usize];
        roads[farm as usize] = if road { 0b1001 } else { 0 };
        board.update_roads(&roads).unwrap();
        // One frame alone, which paints its pages as it draws. `picture_at` would paint them before the find begins to show.
        let size = [720, 480];
        let first = gpu.target(size).create_view(&Default::default());
        board.draw(&gpu.device, &gpu.queue, &first, size, 5.);
        let mut look = |seconds| gpu.picture_at(&mut board, size, seconds);
        let still = look(0.);
        (still, (6..=18).map(|k| look(k as f32)).collect::<Vec<_>>())
    };
    let (plain, _) = film(true, false);
    let films = [true, false].map(|known| film(known, true));
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage, x, y| {
        let [a, b] = [a, b].map(|p| p.get_pixel(x, y).0);
        a[1].abs_diff(b[1])
    };
    for (known, (still, moves)) in [true, false].into_iter().zip(&films) {
        let (mut road, mut edge, mut crops, mut on) = (0, 0, 0, 0);
        for (x, y, _) in still.enumerate_pixels() {
            let most = moves.iter().map(|m| apart(m, still, x, y)).max().unwrap();
            // The bed brightens the field. The banks and dust darken it. In roaded()
            // dust reaches 4.7 units past the bed. The rough edge can reach beyond that.
            // A little crop light there can round to one green step on Mesa.
            let change = i16::from(still.get_pixel(x, y)[1]) - i16::from(plain.get_pixel(x, y)[1]);
            if change > 24 {
                (road, on) = (road.max(most), on + 1);
            } else if change < -24 {
                edge = edge.max(most);
            } else {
                crops = crops.max(most);
            }
        }
        let what =
            format!("always known {known}: road {road} on {on} pixels, edge {edge}, crops {crops}");
        println!("{what}");
        assert!(on > 2000 && road == 0 && edge <= 1 && crops >= 8, "{what}");
    }
}

/// A river and the sea lie in the farms' own hexes. The same land without farms, at the same moments, tells what the water does alone.
#[test]
fn a_gust_leaves_a_farms_river_and_beach_alone() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let tiles = vec![("Grassland", true, 0); count as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let first = 6 * SIZE[0] + 4;
    let [x, y] = middle(first);
    // The middle of the edge the two farms share. The water lies to its right, straight up and down the map.
    let x = x + 31.176_915;
    let farms = |k: i32| serde_json::json!({"tile": first + k, "kind": "Farm", "upgraded": false, "pillaged": false});
    let (river, coast) = (14., 22.);
    for sea in [false, true] {
        let texel = |i: u32| {
            let dx = 2. * (i % size[0]) as f32 + 1. - 31.176_915 - x;
            if sea {
                let inland = (128. + 8. * (coast - dx)).clamp(0., 255.) as u8;
                // A river's far edge, or the board would bend this straight coast.
                return [inland, 0, 90, 40];
            }
            let inside = 1.25 - (dx - river).abs();
            let near = (128. + 16. * inside).clamp(0., 255.) as u8;
            [255, near, 90, if near > 0 { 40 } else { 0 }]
        };
        let texels: Vec<u8> = (0..size[0] * size[1]).flat_map(texel).collect();
        // The last is farther out than the whole of a large map, where a river is painted wider than it is.
        for (zoom, least) in [(4., 8), (1.25, 8), (0.45, 2), (0.06, 0)] {
            let film = |tilled: bool| {
                let mut board = bare_board(&gpu, &packet.to_string(), (size, texels.clone()));
                if tilled {
                    let both = serde_json::json!([0, [farms(0), farms(1)]]);
                    board.update_improvements(&both.to_string()).unwrap();
                }
                board.set_view([x, y], zoom, 90., 0., [360., 240.]).unwrap();
                let mut look = |k: i32| gpu.picture_at(&mut board, [720, 480], k as f32);
                (0..=12).map(&mut look).collect::<Vec<_>>()
            };
            let (tilled, bare) = (film(true), film(false));
            let (mut water, mut open, mut other, mut ripe, mut flows) = (0, 0, 0, 0, 0);
            for (px, py, _) in tilled[0].enumerate_pixels() {
                let [dx, dy] = [(px, 360.), (py, 240.)]
                    .map(|(at, half)| (at as f32 + 0.5 - half) / (2. * zoom));
                let of = |film: &[image::RgbaImage], k: usize, c: usize| {
                    i32::from(film[k].get_pixel(px, py).0[c])
                };
                // How far apart the two boards' changes are, at the same moment.
                let apart = |k: usize, c: usize| {
                    let change = |film: &[image::RgbaImage]| of(film, k, c) - of(film, 0, c);
                    (change(&tilled) - change(&bare)).abs()
                };
                let most = |of: &dyn Fn(usize, usize) -> i32| {
                    (0..=12)
                        .flat_map(|k| (0..3).map(move |c| (k, c)))
                        .map(|(k, c)| of(k, c))
                        .max()
                        .unwrap()
                };
                if dx.abs() > 64. || dy.abs() > 38. {
                    other = other.max(most(&apart));
                    continue;
                }
                let off = if sea { coast - dx } else { (dx - river).abs() };
                if off < if sea { 9. } else { 6.5 } {
                    water = water.max(most(&apart));
                }
                // Well in the water, the paint under it does not show.
                if off < if sea { -6. } else { 1. } {
                    open = open.max(most(&|k, c| (of(&tilled, k, c) - of(&bare, k, c)).abs()));
                    flows = flows.max(most(&|k, c| (of(&bare, k, c) - of(&bare, 0, c)).abs()));
                }
                if (dx + 4.).hypot(dy + 12.) < 1.5 {
                    ripe = ripe.max(most(&apart));
                }
            }
            let what = format!(
                "sea {sea}, zoom {zoom}: water and its edge {water}, open water {open}, moves {flows}, other land {other}, ripe {ripe}"
            );
            println!("{what}");
            assert!(water <= 3 && other == 0 && ripe >= least, "{what}");
            // There a pixel is wider than the river, and the crops ask for nothing.
            if least > 0 {
                assert!(open <= 3 && flows > 0, "{what}");
            } else {
                assert!(ripe <= 1, "{what}");
            }
        }
    }
}

/// Near the sea the third number of a river's texels turns from a bearing into the depth of the water. A river that runs
/// straight looks the same there whatever the depth: a depth read as a bearing would show it breaking up, as at a bend.
#[test]
fn the_depth_of_the_sea_never_bends_a_river() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []}).to_string();
    let [x, y] = middle(5 * SIZE[0] + 5);
    let (size, _) = shores(&land(|_| true).1, 4., [0; 4]);
    // East along a row to a shore that crosses it.
    let texels = |depth: u8| {
        let texel = |at: u32| {
            let [east, south] = [at % size[0], at / size[0]].map(|n| n as f32 * 2.);
            let inland = (128. + 8. * (x + 20. - (east - 30.2))).clamp(0., 255.) as u8;
            let inside = (128. + 16. * (2.4 - (south - 35. - y).abs()).max(-8.)) as u8;
            // As `carve` in shoreField.ts writes it: bearing 0 is east.
            let told = inland >= 152 && inside > 80;
            [inland, inside, if told { 0 } else { depth }, 77]
        };
        (0..size[0] * size[1]).flat_map(texel).collect()
    };
    let wide = 640;
    let look = |depth: u8| {
        let mut board = bare_board(&gpu, &packet, (size, texels(depth)));
        board
            .set_view([x + 13., y], 8., 90., 0., [320., 200.])
            .unwrap();
        [2., 4.5, 7.].map(|seconds| gpu.picture_at(&mut board, [wide, 400], seconds))
    };
    let (east, west) = (look(0), look(128));
    // Sixteen pixels a unit, `inland` 5 to 11 of them from the shore, and the middle of the water.
    let (from, to) = (
        (wide / 2) as i32 + (16. * -4.) as i32,
        (wide / 2) as i32 + 32,
    );
    for (a, b) in east.iter().zip(&west) {
        for (px, py) in (from..to).flat_map(|px| (184..216).map(move |py| (px as u32, py))) {
            let off = apart(a, b, px, py);
            assert!(off < 2., "{px} {py}: {off}");
        }
    }
    // The river does run: this is not still water, or dry land.
    let moved = |px| (184..216).any(|py| apart(&east[0], &east[1], px, py) > 2.);
    assert!((from..to).any(|px| moved(px as u32)));
}

/// One unit in the middle of a small board, `clip` and `share` as in a pose's row.
fn figure(
    gpu: &Gpu,
    kind: &str,
    people: Option<&str>,
) -> impl FnMut(f32, f32, f32) -> image::RgbaImage {
    figure_with(gpu, kind, people, &|_| {})
}

/// The same with another manifest.
fn figure_with(
    gpu: &Gpu,
    kind: &str,
    people: Option<&str>,
    edit: &dyn Fn(&mut serde_json::Value),
) -> impl FnMut(f32, f32, f32) -> image::RgbaImage {
    let mut draw = giving(gpu, kind, people, edit);
    move |seconds, clip, share| draw(seconds, clip, share, 0., 1.)
}

/// The same, as it leans this far east, on a way of so many hexes.
fn giving(
    gpu: &Gpu,
    kind: &str,
    people: Option<&str>,
    edit: &dyn Fn(&mut serde_json::Value),
) -> impl FnMut(f32, f32, f32, f32, f32) -> image::RgbaImage {
    numbered(gpu, 1, kind, people, edit)
}

/// The same for the unit of this number.
fn numbered(
    gpu: &Gpu,
    id: u32,
    kind: &str,
    people: Option<&str>,
    edit: &dyn Fn(&mut serde_json::Value),
) -> impl FnMut(f32, f32, f32, f32, f32) -> image::RgbaImage {
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    let mut board = small_board(gpu, &land.to_string(), shore);
    let units = serde_json::json!([0, [{"id": id, "kind": kind, "faction": people.filter(|p| *p != "Barbarians"),
        "raider": people == Some("Barbarians"), "color": [20, 80, 100, 255]}]]);
    board.update_units(&units.to_string()).unwrap();
    let wanted = board.packs_wanted();
    gpu.install_with(&mut board, &wanted, edit);
    let home = SIZE[0] * 4 + 5;
    let [x, y] = middle(home);
    // Keep both wingtips in the lean test's sampling strip as the fighter grows.
    let framing = if kind == "Fighter" {
        unit_scale("unit-fighter")
    } else {
        1.
    };
    board
        .set_view([x, y - 14. * framing], 2.4 / framing, 50., 0., [160., 120.])
        .unwrap();
    move |seconds, clip, share, lean, hexes| {
        let row = [
            0.,
            home as f32,
            x,
            y,
            0.,
            0.,
            clip,
            share,
            hexes,
            0.,
            0.,
            x,
            y,
            x,
            y,
            lean,
            0.,
        ];
        assert_eq!(board.pose_units(&row).len(), 1);
        gpu.picture_at(&mut board, [320, 240], seconds)
    }
}

/// A horse brings all four feet round on every hex, so a hex later it is in the same place of its stride.
#[test]
fn a_horse_goes_a_whole_round_to_a_hex() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut draw = giving(&gpu, "Cavalry", None, &|_| {});
    let [first, half, next] = [0.5, 1., 1.5].map(|hexes| draw(0., 1., hexes, 0., 3.));
    let apart = |b: &image::RgbaImage| {
        let off = first
            .iter()
            .zip(b.iter())
            .filter(|(a, b)| a.abs_diff(**b) > 8);
        off.count()
    };
    let [half, next] = [half, next].map(|b| apart(&b));
    assert!(half > 3000 && next * 20 < half, "{half} {next}");
}

/// Two of a kind that set off together stand alike at both ends of the way, and lift different feet in between.
#[test]
fn two_of_a_kind_never_march_in_step() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for (kind, people) in [
        ("Spearman", None),
        ("Settler", None),
        ("Horseman", None),
        ("Cavalry", None),
        ("Archer", Some("Egypt")),
        ("Knight", Some("India")),
        ("FieldCannon", None),
    ] {
        let mut two = [1, 2].map(|id| numbered(&gpu, id, kind, people, &|_| {}));
        // On a stopped clock nobody breathes, which each does in his own time too.
        let mut apart = |share: f32| {
            let [a, b] = two.each_mut().map(|draw| draw(0., 1., 2. * share, 0., 2.));
            a.pixels()
                .zip(b.pixels())
                .filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 24))
                .count()
        };
        assert_eq!([0., 1.].map(&mut apart), [0, 0], "{kind}");
        for share in [0.25, 0.4, 0.5, 0.7] {
            let off = apart(share);
            assert!(off > 100, "{kind}: {off} pixels at {share} of the way");
        }
    }
}

/// People, a vehicle and an aircraft go the way they are pushed, and the ring under them stays where it is.
#[test]
fn a_struck_piece_leans_and_its_ring_does_not() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for (kind, lean, rows) in [
        ("Spearman", 0.15, 10..60),
        ("Tank", 0.1, 50..90),
        ("Fighter", 0.15, 20..80),
    ] {
        let mut draw = giving(&gpu, kind, None, &|_| {});
        let [still, east, west] = [0., lean, -lean].map(|lean| draw(0., 0., 0., lean, 1.));
        let _ = std::env::var("LEGATUM_LEAN").map(|to| {
            for (name, a) in [("still", &still), ("east", &east)] {
                a.save(format!("{to}/{kind}-{name}.png")).unwrap();
            }
        });
        let far = |a: &image::RgbaImage, x: u32, y: u32| {
            let (now, rest) = (a.get_pixel(x, y), still.get_pixel(x, y));
            (0..3).map(|k| now[k].abs_diff(rest[k])).max()
        };
        // From where to where across it changed.
        let across = |a: &image::RgbaImage| {
            let on = |x: &u32| rows.clone().any(|y| far(a, *x, y) > Some(60));
            let mut changed = (0..a.width()).filter(on);
            let first = changed.next().unwrap();
            (first, changed.next_back().unwrap())
        };
        let [e, w] = [&east, &west].map(across);
        assert!(w.0 + w.1 + 4 < e.0 + e.1, "{kind}: {e:?} {w:?}");
        // Its owner's colour is in the ring. Nothing of the piece covers that on its left.
        let rim = |a: &image::RgbaImage| {
            let blue = |x: u32, y: u32| {
                let p = a.get_pixel(x, y);
                p[2] > p[0].saturating_add(60)
            };
            (0..a.width()).find(|x| (120..230).any(|y| blue(*x, y)))
        };
        let [before, e, w] = [&still, &east, &west].map(|a| rim(a).unwrap());
        // A shadow may darken its last pixel.
        assert!(
            e.abs_diff(before) < 2 && w.abs_diff(before) < 2,
            "{kind}: {before} {e} {w}"
        );
    }
}

#[test]
fn people_stand_still_on_a_stopped_clock_and_never_jump() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let apart = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let off = a
            .iter()
            .zip(b.iter())
            .map(|(a, b)| u64::from(a.abs_diff(*b)));
        off.sum::<u64>()
    };
    let kinds = ["Spearman", "Archer", "Rifleman", "Horseman", "Pikeman"].map(|k| (k, None));
    for (kind, people) in kinds
        .into_iter()
        .chain([("Spearman", Some("Barbarians")), ("Knight", Some("India"))])
    {
        let mut draw = figure(&gpu, kind, people);
        let still = draw(0., 0., 0.);
        // A movement that starts or ends on a stopped clock does so from the same pose.
        for (clip, share) in [(1., 0.), (1., 1.), (2., 0.), (2., 1.), (4., 0.)] {
            let other = apart(&still, &draw(0., clip, share));
            assert!(other < 2000, "{kind} {clip} {share}: {other}");
        }
        // At three moments of the clip, against how far it goes between them.
        let standing = [1., 2.2, 3.4].map(|t| (t, draw(t, 0., 0.)));
        let moved =
            apart(&standing[0].1, &standing[1].1).max(apart(&standing[1].1, &standing[2].1));
        assert!(moved > 20_000, "{kind} moved {moved}");
        for (t, alone) in &standing {
            for (clip, share) in [(1., 0.), (1., 1.), (2., 0.), (2., 1.), (4., 0.)] {
                let jump = apart(alone, &draw(*t, clip, share));
                assert!(
                    jump * 8 < moved,
                    "{kind} {clip} {share} at {t}: {jump} of {moved}"
                );
            }
        }
    }
}

const TEAL: [u8; 4] = [20, 80, 100, 255];

/// Draws one of `kind` in its owner's colour, alone on level land, `gone` so far, as the clip of that number leaves it.
fn going<'a>(
    gpu: &'a Gpu,
    kind: &str,
    color: [u8; 4],
    clip: f32,
    (facing, fall): (f32, f32),
    contact_shade: bool,
) -> impl FnMut(f32) -> image::RgbaImage + 'a {
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    let mut board = small_board(gpu, &land.to_string(), shore);
    if !contact_shade {
        board.without_contact_shade();
    }
    let unit = serde_json::json!({"id": 1, "kind": kind, "color": color});
    board
        .update_units(&serde_json::json!([0, [unit]]).to_string())
        .unwrap();
    gpu.packs(&mut board);
    let home = SIZE[0] * 4 + 5;
    let [x, y] = middle(home);
    board
        .set_view([x, y - 14.], 2.4, 50., 0., [160., 120.])
        .unwrap();
    move |gone| {
        // An aircraft's height stands where the others have the length of their walk, and a fall is over.
        let (done, total) = if clip == 8. { (0., 12.) } else { (1., fall) };
        let (home, turn) = (home as f32, facing.to_radians());
        let row = [
            0., home, x, y, turn, 1., clip, done, total, 0., gone, x, y, x, y, 0., 0.,
        ];
        assert_eq!(board.pose_units(&row), [1]);
        gpu.picture_at(&mut board, [320, 240], 0.)
    }
}

/// Toward the camera, with the first of the falls: all that this asks of whoever has only one.
const AHEAD: (f32, f32) = (0., 0.);
/// The six ways a unit can face, in degrees, and which of a rider's falls the page asks for then (`unitPoses.ts`): E, SE, SW, W, NW and NE.
const FACINGS: [(f32, f32); 6] = [
    (-90., 0.),
    (-30., 0.),
    (30., 1.),
    (90., 1.),
    (150., 2.),
    (-150., 3.),
];

/// Whatever goes fades whole over the land behind it: an aircraft in the air, and one who fell. Half
/// gone every part of it shows by half, so that no leg or shield outlasts the rest, and gone it leaves nothing.
#[test]
fn an_aircraft_and_the_fallen_fade_over_the_land() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut wrong = vec![];
    for (kind, clip) in [
        ("JetBomber", 8.),
        ("Spearman", 4.),
        ("Horseman", 4.),
        ("Cavalry", 4.),
        ("Tank", 4.),
        ("MechanisedInfantry", 4.),
    ] {
        // Contact shade goes sooner than he does, so his own fading is measured without it (the next test but one has the shade).
        // What goes out in the last frame is measured with it, as it is seen.
        let [gone, late, half, whole] =
            [1., 0.9, 0.5, 0.].map(going(&gpu, kind, TEAL, clip, AHEAD, false));
        let [land, last] = [1., 0.95].map(going(&gpu, kind, TEAL, clip, AHEAD, true));
        let (mut seen, mut off, mut even, mut left) = (0, 0., 0, 0.);
        let (mut all, mut between) = (0, 0);
        for (x, y, a) in gone.enumerate_pixels() {
            for i in 0..3 {
                let [a, l, b, c, land, last] = [
                    a,
                    late.get_pixel(x, y),
                    half.get_pixel(x, y),
                    whole.get_pixel(x, y),
                    land.get_pixel(x, y),
                    last.get_pixel(x, y),
                ]
                .map(|p| f32::from(p.0[i]));
                if (a - c).abs() > 60. {
                    let share = (b - a) / (c - a);
                    all += 1;
                    between += usize::from((-0.15..1.15).contains(&share));
                    // The shadow on him goes sooner than he does too. Late in the fade there is none, and the tenth of him that shows
                    // then tells how bright he is without it. He is measured where that is no brighter than he was whole.
                    if a + 10. * (l - a) - c < 25. {
                        seen += 1;
                        off += share;
                        left += (last - land) / (c - a);
                        even += usize::from((0.25..0.85).contains(&share));
                    }
                }
            }
        }
        let [share, left] = [off, left].map(|sum| sum / seen.max(1) as f32);
        eprintln!(
            "drew a {kind}: {seen} values differ, half gone shows {share}, nearly gone {left}, {even} alike, {between} of {all} between"
        );
        // Nothing is left to go out from one frame to the next.
        if seen < 500
            || !(0.35..0.65).contains(&share)
            || left > 0.15
            || even * 100 < seen * 90
            || between * 100 < all * 95
        {
            wrong.push(kind);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Whose a unit is shows on the ground round it, and only there. The ring has gone by the time a lost unit lies on the ground.
#[test]
fn a_unit_stands_in_a_ring_of_its_owners_colour() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for kind in ["Spearman", "Horseman", "Tank", "JetBomber"] {
        let owned = |clip: f32| {
            let [one, two] = [TEAL, [230, 60, 30, 255]]
                .map(|color| going(&gpu, kind, color, clip, AHEAD, true)(0.));
            let apart = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| {
                (0..3).any(|k| a[k].abs_diff(b[k]) > 60)
            };
            one.pixels().zip(two.pixels()).filter(apart).count()
        };
        let [stands, lies] = [0., 4.].map(owned);
        eprintln!("drew a {kind}: the owner's colour in {stands} places, and in {lies} once lost");
        assert!(stands > 1000 && lies == 0, "{kind}: {stands} {lies}");
    }
}

/// Only the land shows through what fades, never a part that the nearer parts hide. Parts of one figure all look alike, so this
/// puts a second one of its kind on the same spot, turned another way: he adds nothing where the first covers him.
#[test]
fn what_fades_still_hides_its_own_parts() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let mut wrong = vec![];
    for kind in ["Horseman", "Tank", "MechanisedInfantry"] {
        let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
        let mut board = small_board(&gpu, &land.to_string(), shore);
        board.without_contact_shade();
        let unit = |id| serde_json::json!({"id": id, "kind": kind, "color": TEAL});
        let units = serde_json::json!([0, [unit(1), unit(2)]]);
        board.update_units(&units.to_string()).unwrap();
        gpu.packs(&mut board);
        let home = SIZE[0] * 4 + 5;
        let [x, y] = middle(home);
        board
            .set_view([x, y - 14.], 2.4, 50., 0., [160., 120.])
            .unwrap();
        // Both have fallen, so that no ring is left round them. The one behind is drawn first, when nothing covers him yet.
        let mut draw = |who: &[f32], gone: f32| {
            let rows: Vec<f32> = (who.iter())
                .flat_map(|&k| {
                    let (home, turn) = (home as f32, 1.2 * k);
                    [
                        k, home, x, y, turn, 1., 4., 1., 0., 0., gone, x, y, x, y, 0., 0.,
                    ]
                })
                .collect();
            assert_eq!(board.pose_units(&rows).len(), who.len());
            gpu.picture_at(&mut board, [320, 240], 0.)
        };
        let [none, rear, near, both] = [&[][..], &[1.], &[0.], &[1., 0.]].map(|who| draw(who, 0.));
        let apart = |a: &image::RgbaImage, b: &image::RgbaImage, x, y| {
            let [a, b] = [a, b].map(|shot| shot.get_pixel(x, y).0);
            (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap()
        };
        let hidden: Vec<_> = none
            .enumerate_pixels()
            .map(|(x, y, _)| (x, y))
            .filter(|&(x, y)| apart(&none, &rear, x, y) > 30 && apart(&none, &near, x, y) > 8)
            .filter(|&(x, y)| apart(&near, &both, x, y) == 0)
            .collect();
        let leaks = [0.5, 0.7, 0.9].map(|gone| {
            let [near, both] = [&[0.][..], &[1., 0.]].map(|who| draw(who, gone));
            let through = |&&(x, y): &&(u32, u32)| apart(&near, &both, x, y) > 4;
            hidden.iter().filter(through).count()
        });
        eprintln!(
            "drew a {kind} over another: {} places hidden, seen through it in {leaks:?} at half, 0.7 and 0.9 gone",
            hidden.len()
        );
        // A few at the edges are only partly covered.
        if hidden.len() < 200 || leaks.iter().any(|&n| n > hidden.len() / 200) {
            wrong.push(kind);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A lost machine is black by the time it lies there. A horse and its rider keep their colours.
#[test]
fn a_lost_machine_blackens_and_a_rider_does_not() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let kept = ["Tank", "Horseman"].map(|kind| {
        let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
        let mut board = small_board(&gpu, &land.to_string(), shore);
        let unit = serde_json::json!({"id": 1, "kind": kind, "color": [20, 80, 100, 255]});
        board
            .update_units(&serde_json::json!([0, [unit]]).to_string())
            .unwrap();
        gpu.packs(&mut board);
        let home = SIZE[0] * 4 + 5;
        let [x, y] = middle(home);
        board
            .set_view([x, y - 14.], 2.4, 50., 0., [160., 120.])
            .unwrap();
        let mut draw = |fallen: f32, gone: f32| {
            let home = home as f32;
            let row = [
                0., home, x, y, 0., 1., 4., fallen, 1., 0., gone, x, y, x, y, 0., 0.,
            ];
            assert_eq!(board.pose_units(&row), [1]);
            gpu.picture_at(&mut board, [320, 240], 0.)
        };
        let bare = draw(0., 1.);
        // How bright the middle of the piece is on average, where it covers the land.
        let [stands, lies] = [0., 1.].map(|fallen| {
            let (mut sum, mut seen) = (0., 0.);
            for (x, y, p) in draw(fallen, 0.).enumerate_pixels() {
                let apart = |i: usize| p.0[i].abs_diff(bare.get_pixel(x, y).0[i]) > 20;
                if (120..200).contains(&x) && (70..150).contains(&y) && (0..3).any(apart) {
                    sum += p.0[..3].iter().map(|&v| f32::from(v)).sum::<f32>();
                    seen += 1.;
                }
            }
            assert!(seen > 500., "{kind}: {seen}");
            sum / seen
        });
        eprintln!("drew a {kind}: {stands} bright as it stands, {lies} as it lies");
        lies / stands
    });
    assert!(kept[0] < 0.75 && kept[1] > 0.85, "{kept:?}");
}

/// The shadow of one who fell goes with him, a little at a time, and what is left of it never lies as a dark patch on what the
/// land shows through.
#[test]
fn the_shadow_of_the_fallen_neither_jumps_nor_shows_through_him() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // Sixty frames a second, for the 350 ms that `SOLID_FALL` (combatFx.ts) gives the fade.
    let frames = 21;
    let share = |k: usize| {
        let k = k as f32 / frames as f32;
        k * k * (3. - 2. * k)
    };
    let sum = |p: &image::Rgba<u8>| p.0[..3].iter().map(|&v| f32::from(v)).sum::<f32>();
    let mut wrong = vec![];
    let others = ["Spearman", "Tank", "MechanisedInfantry"].map(|kind| (kind, AHEAD));
    // A rider's fall goes by the way he faces. No unit faces the camera, but that view of the fall to his left is the darkest.
    let rides = ["Horseman", "Cavalry"]
        .into_iter()
        .flat_map(|kind| (FACINGS.into_iter().chain([(0., 1.)])).map(move |way| (kind, way)));
    for (kind, way) in others.into_iter().chain(rides) {
        let mut draw = going(&gpu, kind, TEAL, 4., way, true);
        let shots: Vec<_> = (0..=frames).map(|k| draw(share(k))).collect();
        let (whole, gone, last) = (&shots[0], &shots[frames], draw(0.95));
        // Where a trace of him is left at the end he lay himself. The rest that was darker lay in his shadow.
        let (mut body, mut shade) = (vec![], vec![]);
        for (x, y, a) in gone.enumerate_pixels() {
            let (a, c) = (sum(a), sum(whole.get_pixel(x, y)));
            let his = (sum(last.get_pixel(x, y)) - a).abs() > 2.;
            if his && (a - c).abs() > 90. {
                body.push((x, y, a, c));
            } else if !his && a - c > 40. {
                shade.push((x, y, a, c));
            }
        }
        let at = |k: usize, (x, y, a, c): (u32, u32, f32, f32)| {
            (a - sum(shots[k].get_pixel(x, y))) / (a - c)
        };
        let (mut before, mut most, mut patch) = (1., 0f32, 0f32);
        for k in 1..=frames {
            let left = shade.iter().map(|&p| at(k, p)).sum::<f32>() / shade.len() as f32;
            most = most.max((before - left).abs());
            before = left;
            let dark = body.iter().filter(|&&p| at(k, p) > 1.35 - share(k));
            patch = patch.max(dark.count() as f32 / body.len() as f32);
        }
        eprintln!(
            "drew a {kind} {way:?}: its shadow goes by {most} in one frame at most, and lies on {patch} of it, {} and {} places",
            body.len(),
            shade.len()
        );
        if body.len() < 500 || shade.len() < 500 || most > 0.35 || patch > 0.05 {
            wrong.push((kind, way));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// A blow rolls a boat as far on a stopped clock and too far off for the swell as it does on the swell.
#[test]
fn a_struck_boat_rolls_as_far_with_the_swell_as_without() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let home = SIZE[0] * 4 + 5;
    let [x, y] = middle(home);
    let mut board = sea(&gpu, [-1, -1], -400.);
    board
        .update_units(r#"[0, [{"id": 1, "kind": "Spearman", "color": [20, 80, 100, 255]}]]"#)
        .unwrap();
    gpu.packs(&mut board);
    let mut rolled = |zoom, seconds| {
        let [still, struck] = [0., 0.06].map(|lean| {
            board
                .set_view([x, y - 6.], zoom, 50., 0., [160., 120.])
                .unwrap();
            let (home, clip, hexes) = (home as f32, 0., 1.);
            let row = [
                0., home, x, y, 0., 0., clip, 0., hexes, 0., 0., x, y, x, y, lean, 0.,
            ];
            assert_eq!(board.pose_units(&row).len(), 1);
            gpu.picture_at(&mut board, [320, 240], seconds)
        });
        let far = still.iter().zip(struck.iter());
        let far = far.map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
        (far, board.ambient())
    };
    // The picture has two pixels to a point, so the swell starts at a zoom of a quarter.
    for (name, without, with) in [
        ("clock", rolled(2.4, 0.), rolled(2.4, 2.)),
        ("far off", rolled(0.245, 2.), rolled(0.255, 2.)),
    ] {
        let ((without, calm), (with, swell)) = (without, with);
        assert_eq!((calm, swell), (0, 8), "{name}");
        assert!(with > 500, "{name}: {with}");
        assert!(
            without * 3 < with * 4 && with * 3 < without * 4,
            "{name}: {without} {with}"
        );
    }
}

/// Look straight down on the most distant pen of a reflected loose group. Its
/// original spot should be open water, even though we reserve both footprints.
#[test]
fn the_loose_pens_are_drawn_on_the_mirrored_side() {
    use legatum_render::board::works;
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tile = (2 * SIZE[0]..8 * SIZE[0])
        .find(|&t| {
            let name = works::pens(t as u32, SIZE[0] as u32);
            (2..12).contains(&(t % SIZE[0])) && works::mirrored(name, t as u32, 0, 0.)
        })
        .unwrap();
    let mut board = sea(&gpu, [-1, -1], -400.);
    let [x, y] = middle(tile);
    let look = [x, y, 4., 90., 0.];
    let sea = see(&gpu, &mut board, look);
    let rows = serde_json::json!([0,[{"tile":tile,"kind":"Aquaculture","upgraded":false,"pillaged":false}]]);
    board.update_improvements(&rows.to_string()).unwrap();
    gpu.packs(&mut board);
    let farm = see(&gpu, &mut board, look);
    let manifest = include_str!("../../../assets/tabletop/works/manifest.json");
    let list: serde_json::Value = serde_json::from_str(manifest).unwrap();
    let feet: works::Feet = serde_json::from_value(list["feet"].clone()).unwrap();
    let colour = works::colour(tile as u32, SIZE[0] as u32);
    let placed = feet.place(
        "fish-floats",
        (tile as usize, colour),
        (0, [0.; 2]),
        0,
        0,
        |_| [f32::MAX; 2],
    );
    let [a, b] = works::moved_by(placed);
    let (sin, cos) = placed.1.sin_cos();
    let filled = |side: f32| {
        // First pen of loose_nets in works.py, in map units.
        let (u, v) = (side * 10., -19.5);
        let at = [
            x + a + u * cos - v * sin,
            y + b + u * sin + v * cos,
            board.ground(x, y),
        ];
        let [px, py] = board
            .view()
            .unwrap()
            .project(at)
            .unwrap()
            .map(|n| (n * 2.) as u32);
        (px - 9..=px + 9)
            .flat_map(|i| (py - 9..=py + 9).map(move |j| [i, j]))
            .filter(|&p| differs(&sea, &farm, p, 12))
            .count()
    };
    let (left, right) = (filled(-1.), filled(1.));
    assert!(right > 200 && left < 50, "left {left}, right {right}");
}

/// A boat in sight rides the swell and asks for the water's own frames. It holds still while the clock does, too far off to be seen
/// moving, and on water that the seat only remembers; and it goes into a voyage, a shot and a sinking from where it lies.
#[test]
fn a_boat_rides_the_swell_only_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let home = SIZE[0] * 4 + 5;
    let [x, y] = middle(home);
    let units = r#"[0, [{"id": 1, "kind": "Spearman", "color": [20, 80, 100, 255]}]]"#;
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let far = |(a, b): &(&image::Rgba<u8>, &image::Rgba<u8>)| {
            (0..3).any(|k| a[k].abs_diff(b[k]) > 24)
        };
        a.pixels().zip(b.pixels()).filter(far).count()
    };
    let mut board = sea(&gpu, [-1, -1], -400.);
    board.update_units(units).unwrap();
    gpu.packs(&mut board);
    let mut draw = |zoom, seconds, clip, share| {
        board
            .set_view([x, y - 6.], zoom, 50., 0., [160., 120.])
            .unwrap();
        let row = [
            0.,
            home as f32,
            x,
            y,
            0.,
            0.,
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
        ];
        assert_eq!(board.pose_units(&row).len(), 1);
        (
            gpu.picture_at(&mut board, [320, 240], seconds),
            board.ambient(),
        )
    };
    let (still, asked) = draw(2.4, 0., 0., 0.);
    assert_eq!(asked, 0, "a stopped clock");
    // A quarter of a swell apart, the masts and the rim have moved against the sky and the sea.
    let moments = [2., 4.4, 6.8, 9.2].map(|t| (t, draw(2.4, t, 0., 0.)));
    let moved = moments.windows(2).map(|w| changed(&w[0].1.0, &w[1].1.0));
    let moved = moved.max().unwrap();
    assert!(moved > 600, "{moved}");
    for (t, (alone, asked)) in &moments {
        assert_eq!(*asked, 8);
        for (clip, share) in [(1., 0.), (1., 1.), (2., 0.), (2., 1.), (4., 0.)] {
            let jump = changed(alone, &draw(2.4, *t, clip, share).0);
            assert!(
                jump * 20 < moved,
                "{clip} {share} at {t}: {jump} of {moved}"
            );
        }
    }
    assert_eq!(draw(2.4, 0., 0., 0.), (still, 0), "as it was");
    assert_eq!(draw(0.1, 6., 0., 0.).1, 0, "too far off");
    // The picture's edge is 33 units from its middle. Past it by more than the hull and the foam reach, it asks for nothing.
    for (aside, asked) in [(68., 0), (-68., 0), (0., 8)] {
        board
            .set_view([x + aside, y - 6.], 2.4, 50., 0., [160., 120.])
            .unwrap();
        gpu.picture_at(&mut board, [320, 240], 6.);
        assert_eq!(board.ambient(), asked, "{aside} aside");
    }

    let mut board = sea(&gpu, [home, -1], -400.);
    board.update_units(units).unwrap();
    let row = [
        0.,
        home as f32,
        x,
        y,
        0.,
        0.,
        0.,
        0.,
        1.,
        0.,
        0.,
        x,
        y,
        x,
        y,
        0.,
        0.,
    ];
    assert!(board.pose_units(&row).is_empty(), "only remembered");
}

/// How it leaves and takes up its standing is in `people_stand_still_on_a_stopped_clock_and_never_jump`.
#[test]
fn a_war_elephant_walks() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut draw = figure(&gpu, "Knight", Some("India"));
    for t in [0., 1., 3.] {
        let standing = draw(t, 0., 0.);
        for share in [0.3, 0.5, 0.7] {
            let step = draw(t, 1., share);
            let moved = standing.pixels().zip(step.pixels());
            let moved = moved.filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 24));
            let moved = moved.count();
            assert!(moved > 300, "{moved} at {t}, {share} of the way");
        }
    }
}

/// A piece with a standing clip and no march goes on standing as it glides along, and doesn't freeze.
#[test]
fn what_has_no_march_stands_as_it_glides() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut draw = figure_with(&gpu, "Knight", Some("India"), &|list| {
        if list["clips"].get("march").is_some() {
            list["clips"].as_object_mut().unwrap().remove("march");
            list.as_object_mut().unwrap().remove("gait");
        }
    });
    let standing = [1., 3.].map(|t| draw(t, 0., 0.));
    assert!(standing[0] != standing[1], "it never moves");
    for (t, alone) in [1., 3.].into_iter().zip(&standing) {
        assert!(*alone == draw(t, 1., 0.5), "at {t}");
    }
    // A stopped clock still stops it.
    assert!(draw(0., 0., 0.) == draw(0., 1., 0.5));
}

/// The Spearman's pack from before he had a clip, listing part of his fall as one: he would drop off his stone, over and over.
#[test]
fn a_pack_whose_idle_runs_into_its_fall_is_refused() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tabletop/unit-foot");
    let mut files: BTreeMap<_, _> = ["mesh.v", "mesh.i", "skin.v", "poses.f32", "manifest.json"]
        .map(|f| (f.to_owned(), std::fs::read(folder.join(f)).unwrap()))
        .into();
    let mut list: serde_json::Value = serde_json::from_slice(&files["manifest.json"]).unwrap();
    let idle = &list["clips"]["idle"];
    let [first, count, poses] =
        [&idle["first"], &idle["count"], &list["poses"]].map(|n| n.as_u64().unwrap() as u32);
    let mut install = |first: u32, poses: u32| {
        list["clips"]["idle"]["first"] = first.into();
        list["poses"] = poses.into();
        files.insert("manifest.json".into(), list.to_string().into_bytes());
        let row = list["bones"].as_u64().unwrap() as usize * 48;
        files
            .get_mut("poses.f32")
            .unwrap()
            .truncate(poses as usize * row);
        let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
        board.install_pack(&gpu.device, &gpu.queue, "unit-foot", &files, &|_, _, _| {
            Ok(())
        })
    };
    assert_eq!(install(first, poses), Ok(()));
    assert!(install(first - count, poses - count).is_err());
}

/// What the page marks on a hex shows all over it, also where a wood stands, and on no other hex.
#[test]
fn a_wood_shows_the_marks_on_its_ground() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles = vec![("Forest", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let known: Vec<bool> = (0..tiles.len()).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let mut board = small_board(&gpu, &packet.to_string(), (size, inland));
    // Red as far south as the middle of the picture.
    let page = image::RgbaImage::from_fn(1024, 1024, |_, y| {
        image::Rgba(if y < 512 { [255, 0, 0, 255] } else { [0; 4] })
    });
    let (corner, whole) = ([380. - 512., 240. - 512.], [1024., 1024.]);
    let send = |to: TexelCopyTextureInfo| gpu.send(to, &page);
    board
        .install_page(&gpu.device, &gpu.queue, [1024; 2], corner, whole, send)
        .unwrap();
    let picture = see(&gpu, &mut board, [380., 240., 2.4, 50., 0.]);
    // Only a few blades of grass and the shade between the crowns are left of the wood.
    let marked = |rows: std::ops::Range<u32>| {
        let at = rows.flat_map(|y| (0..1440).map(move |x| (x, y)));
        at.filter(|&(x, y)| matches!(picture.get_pixel(x, y).0, [30..=255, 0..8, 0..8, _]))
            .count()
    };
    let shown = marked(0..425) as f32 / (425. * 1440.);
    assert!(shown > 0.98, "the wood hides its marks: {shown}");
    assert_eq!(marked(460..900), 0, "marks on another's ground");
    // A faint mark stays on a wood just found while its crowns come out of the fog.
    let mut old = packet.clone();
    for t in 0..SIZE[0] * SIZE[1] {
        if (middle(t)[0] - 380.).hypot(middle(t)[1] - 240.) < 100. {
            old["tiles"][t as usize] = serde_json::Value::Null;
        }
    }
    let page = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([97, 0, 0, 97]));
    let send = |to: TexelCopyTextureInfo| gpu.send(to, &page);
    board
        .install_page(&gpu.device, &gpu.queue, [1024; 2], corner, whole, send)
        .unwrap();
    board.update(&gpu.device, &old.to_string()).unwrap();
    gpu.picture_at(&mut board, [1440, 900], 4.);
    board.update(&gpu.device, &packet.to_string()).unwrap();
    let mut red = |seconds| -> Vec<i32> {
        let picture = gpu.picture_at(&mut board, [1440, 900], seconds);
        (picture.pixels())
            .map(|p| i32::from(p.0[0]) - i32::from(p.0[1]))
            .collect()
    };
    let way = [5., 5.1, 5.15, 5.2, 5.25, 5.3, 5.4].map(&mut red);
    let rest = red(6.);
    let mean = rest.iter().sum::<i32>() / rest.len() as i32;
    assert!(mean > 40, "no mark at rest: {mean}");
    let faded = |way: Vec<i32>| {
        let less = |(way, rest): &(&i32, &i32)| **way + 15 < **rest;
        way.iter().zip(&rest).filter(less).count()
    };
    let lost = way.map(faded);
    println!("marks lost on the way: {lost:?}, {mean} at rest");
    assert!(lost.iter().all(|&lost| lost < rest.len() / 50), "{lost:?}");
}

/// The same as below on dry land: nothing there is beside a river, which would keep the page's own coast, and what lies under
/// the unknown begins at its very edge.
#[test]
fn unseen_dry_land_changes_no_pixel() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|i| i % 3 != 0);
    let mut boards = [[0, 0, 0, 0], [255, 255, 255, 255], [128, 200, 30, 90]]
        .map(|under| small_board(&gpu, &packet, dry_shores(&known, under)));
    for view in [VIEWS[0], VIEWS[2]] {
        let [first, rest @ ..] = boards.each_mut().map(|b| see(&gpu, b, view));
        for (k, other) in rest.iter().enumerate() {
            let differ = first.pixels().zip(other.pixels()).filter(|(a, b)| a != b);
            assert_eq!(differ.count(), 0, "{view:?} tells of unknown land ({k})");
        }
    }
}

/// Whatever land lies under a hex the seat has not explored, no pixel shows it: no shore, slope, tree, shadow or pick.
#[test]
fn unseen_land_changes_no_pixel() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|i| i % 3 != 0);
    let mut packet: serde_json::Value = serde_json::from_str(&packet).unwrap();
    // The natural wonders, in the middle of the picture and each beside a hex the seat has not explored.
    let away = |t: i32, to: [f32; 2]| (middle(t)[0] - to[0]).hypot(middle(t)[1] - to[1]);
    let mut edges: Vec<i32> = (0..SIZE[0] * SIZE[1])
        .filter(|&t| known[t as usize] && t % 9 != 4)
        .filter(|&t| (0..SIZE[0] * SIZE[1]).any(|o| !known[o as usize] && away(o, middle(t)) < 63.))
        .collect();
    edges.sort_by(|a, b| away(*a, [380., 240.]).total_cmp(&away(*b, [380., 240.])));
    let mut wonders: Vec<_> = edges.into_iter().zip(WONDERS).collect();
    assert_eq!(wonders.len(), WONDERS.len());
    wonders.sort();
    packet["wonders"] = serde_json::json!(wonders);
    let packet = packet.to_string();
    // A texel reaches as far as its neighbour, and the ground looks a unit or two about itself.
    let mut boards = [[0, 0, 0, 0], [255, 255, 255, 255], [128, 200, 30, 90]]
        .map(|under| small_board(&gpu, &packet, shores(&known, 4., under)));
    // Roads that lead off into the unknown, over rivers and out of walled towns.
    let roads: Vec<u8> = (0..known.len())
        .map(|i| if known[i] { (i * 13 % 64) as u8 } else { 0 })
        .collect();
    let towns: Vec<_> = (0..known.len())
        .filter(|&i| known[i] && i % 9 == 4)
        .map(|i| (i, i, 1, 5, "Sparta", 1, 20 * (i % 2)))
        .collect();
    // Everyone is told of a built wonder, also on land he has not explored. Some stand there, each beside known land.
    let mut dark: Vec<_> = (0..SIZE[0] * SIZE[1])
        .filter(|&t| !known[t as usize])
        .collect();
    dark.sort_by(|a, b| away(*a, [380., 240.]).total_cmp(&away(*b, [380., 240.])));
    let free = |t: &i32| known[*t as usize] && t % 9 != 4 && !wonders.iter().any(|w| w.0 == *t);
    let open = (0..SIZE[0] * SIZE[1]).find(free).unwrap();
    let mut built = vec![
        (dark[0], "MaribDam", 0),
        (dark[1], "GrandCanal", 2),
        (dark[2], "YamRelayStation", 0),
        (open, "GreatLibrary", 0),
    ];
    built.sort();
    for board in &mut boards {
        board.update_roads(&roads).unwrap();
        board
            .update_cities(&serde_json::json!([0, towns]).to_string())
            .unwrap();
        board
            .update_landmarks(&serde_json::json!([0, built]).to_string())
            .unwrap();
        gpu.packs(board);
        assert_eq!(board.landmarks().len(), built.len());
        // The road of a hex the seat has not explored never gets this far.
        let mut told = roads.clone();
        told[known.iter().position(|k| !k).unwrap()] = 1;
        assert!(board.update_roads(&told).is_err());
        // Nor does a border there.
        assert!(board.update_borders(&told).is_err());
        // Nor does a wonder nobody has shown him.
        let mut told: serde_json::Value = serde_json::from_str(&packet).unwrap();
        let hidden = known.iter().position(|k| !k).unwrap();
        told["wonders"] = serde_json::json!([[hidden, "Uluru"]]);
        assert!(board.update(&gpu.device, &told.to_string()).is_err());
        assert!(board.packs_wanted().is_empty(), "a pack is missing");
    }
    // Far off and near by, too: at its lowest the view looks in under whatever stands up.
    let more = [[380., 240., 0.4, 20., 120.], [150., 300., 2.4, 20., 250.]];
    for view in VIEWS.into_iter().chain(more) {
        let [first, rest @ ..] = boards.each_mut().map(|b| see(&gpu, b, view));
        // Vellum, from the fog's darkest to its lightest.
        let fog = |p: &&image::Rgba<u8>| p[0] > 180 && (4..48).contains(&(p[0] - p[2].min(p[0])));
        let fog = first.pixels().filter(fog).count();
        assert!(fog > 20_000, "{view:?} hardly shows the fog, {fog} pixels");
        for (k, other) in rest.iter().enumerate() {
            let differ: Vec<_> = (first.enumerate_pixels().zip(other.pixels()))
                .filter(|((_, _, a), b)| a != b)
                .map(|((x, y, a), b)| (boards[0].pick([x as f32 / 2., y as f32 / 2.]), a.0, b.0))
                .collect();
            let some = &differ[..differ.len().min(4)];
            assert!(
                differ.is_empty(),
                "{view:?} shows what lies under unknown land ({k}): {} pixels, {some:?}",
                differ.len()
            );
        }
    }
    let heights = |b: &Board| {
        (0..300)
            .map(|k| b.ground(k as f32 * 2.7, k as f32 * 1.6))
            .collect::<Vec<_>>()
    };
    assert_eq!(heights(&boards[0]), heights(&boards[1]));
    for tile in (0..known.len()).filter(|&t| !known[t]) {
        let [x, y] = middle(tile as i32);
        assert_eq!(
            boards[1].ground(x, y),
            0.,
            "unknown hex {tile} has a height"
        );
    }
}

/// A game that has come in turn by turn looks the same as the whole of it at once: nothing is left where it stood, no
/// ground is left as it was, and nothing is planted twice or not at all.
#[test]
fn a_game_that_grew_looks_like_the_same_game_opened_afresh() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (d, q) = (&gpu.device, &gpu.queue);
    const STEPS: i32 = 11;
    let count = SIZE[0] * SIZE[1];
    // A number of a hex's own, below 140. Each step changes one thing on the hexes whose number comes up.
    let own = |i: i32, salt: u32| {
        ((i as u32 * 7919 + salt * 104_729).wrapping_mul(2_654_435_761) >> 12) as i32 % 140
    };
    let turns = |step: i32, kind: i32| (step + 4 - kind) / 5;
    let tiles = |step: i32| {
        let tile = |i| {
            let known = own(i, 1) < 80 + 2 * turns(step, 0);
            known.then(|| {
                (
                    TERRAINS[(i * 5 % 9) as usize],
                    (own(i, 2) + step) % 3 > 0,
                    0,
                )
            })
        };
        (0..count).map(tile).collect::<Vec<_>>()
    };
    let shore = |step| {
        let known: Vec<bool> = tiles(step).iter().map(Option::is_some).collect();
        let (size, mut texels) = shores(&known, 4., [128, 0, 0, 0]);
        // A bay here and there.
        for i in (0..count).filter(|i| own(*i, 3) < 2 * turns(step, 4)) {
            let [x, y] = middle(i);
            let [x, y] = [(x + 30.2) / 2., (y + 35.) / 2.].map(|v| v as i32);
            for (k, texel) in texels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let [dx, dy] = [k as i32 % size[0] as i32 - x, k as i32 / size[0] as i32 - y];
                if dx.abs().max(dy.abs()) < 9 {
                    texel[0] = 100;
                }
            }
        }
        (size, texels)
    };
    let send = |board: &mut Board, step: i32, whole: bool| {
        let tiles = tiles(step);
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        board.update(d, &packet.to_string()).unwrap();
        let (size, texels) = shore(step);
        // The host sends only the rows between the first and the last that changed.
        let row = size[0] as usize * 4;
        let old = if whole { vec![] } else { shore(step - 1).1 };
        let mut rows = (0..size[1] as usize)
            .filter(|r| whole || texels[r * row..][..row] != old[r * row..][..row]);
        if let Some(first) = rows.next() {
            let last = rows.next_back().unwrap_or(first) + 1;
            let place = [0, first as u32, size[0], (last - first) as u32];
            board
                .update_shores(d, q, size, place, &texels[first * row..last * row])
                .unwrap();
        }
        let dry =
            |i: &i32| tiles[*i as usize].is_some_and(|t| !["Coast", "Mountains"].contains(&t.0));
        let cities: Vec<_> = (0..count)
            .filter(|i| dry(i) && own(*i, 4) < 5 + 2 * turns(step, 2))
            // Every other one has Walls, whose feet go down to whatever land comes to lie under them.
            .map(|i| (i, i, 1, 1, "Sparta", i % 2, 0))
            .collect();
        board
            .update_cities(&serde_json::json!([0, cities]).to_string())
            .unwrap();
        // Some works go up and others go.
        let up = 2 * turns(step, 3);
        let works: Vec<_> = (0..count)
            .filter(|i| dry(i) && (up..40 + up).contains(&own(*i, 5)))
            .map(|i| {
                let kind = ["Farm", "Mine", "Pasture", "LumberMill"][own(i, 6) as usize % 4];
                serde_json::json!({"tile": i, "kind": kind, "upgraded": false, "pillaged": own(i, 9) < 40 + 2 * up})
            })
            .collect();
        board
            .update_improvements(&serde_json::json!([0, works]).to_string())
            .unwrap();
        let roads: Vec<u8> = (0..count)
            .map(|i| match tiles[i as usize].is_some() {
                true if own(i, 7) < 15 + 2 * turns(step, 1) => own(i, 8) as u8 % 64,
                _ => 0,
            })
            .collect();
        board.update_roads(&roads).unwrap();
    };
    let mut names = std::collections::BTreeSet::new();
    let mut any = Board::new(d, TextureFormat::Rgba8Unorm);
    for step in 0..STEPS {
        send(&mut any, step, true);
        names.extend(any.packs_wanted());
    }
    // Where two models meet at one depth the first drawn shows, so every board has the packs in the same order.
    let names: Vec<_> = names.into_iter().collect();
    let fresh = |step| {
        let mut board = Board::new(d, TextureFormat::Rgba8Unorm);
        gpu.grounds(&mut board);
        send(&mut board, step, true);
        gpu.install(&mut board, &names);
        board
    };
    let mut grown = fresh(0);
    see(&gpu, &mut grown, VIEWS[1]);
    for step in 1..STEPS {
        send(&mut grown, step, false);
        let mut fresh = fresh(step);
        // Paint left from another view may be a little finer than this view asks for, so both boards see them all first.
        for board in [&mut grown, &mut fresh] {
            for view in VIEWS {
                see(&gpu, board, view);
            }
        }
        for view in &VIEWS[..2] {
            let [a, b] = [&mut grown, &mut fresh].map(|b| see(&gpu, b, *view));
            // The two boards keep their paint in different places, so its colours may round to the next level.
            let near = |a: &image::Rgba<u8>, b: &image::Rgba<u8>| {
                a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) < 2)
            };
            let pixels = a.enumerate_pixels().zip(b.pixels());
            let round = pixels.clone().filter(|((_, _, a), b)| a != b).count();
            let differ: Vec<_> = pixels
                .filter(|((_, _, a), b)| !near(a, b))
                .map(|((x, y, a), b)| (fresh.pick([x as f32 / 2., y as f32 / 2.]), a.0, b.0))
                .collect();
            let some = &differ[..differ.len().min(4)];
            assert!(
                differ.is_empty() && round < 5000,
                "step {step}, {view:?}: {} of {round} pixels, {some:?}",
                differ.len()
            );
        }
        for k in 0..400 {
            let [x, y] = [k as f32 * 2.1, (k * 37 % 500) as f32];
            assert_eq!(
                grown.ground(x, y),
                fresh.ground(x, y),
                "step {step}, {x} {y}"
            );
        }
    }
}

/// A wood takes its ground from what lies round it, so new land may change the ground of the woods beside it, and with it the
/// paint two hexes off. That reaches into stored pages which the new land itself does not touch.
#[test]
fn new_land_repaints_as_far_as_the_woods_beside_it_colour() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let (size, _) = shores(&land(|_| true).1, 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let packet = |found: Option<i32>, new: i32| {
        let tile = |i| {
            let ground = if i == new { "Tundra" } else { "Forest" };
            (i != new || found.is_some()).then_some((ground, true, 0))
        };
        let tiles: Vec<_> = (0..count).map(tile).collect();
        serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []})
            .to_string()
    };
    // Pages and hexes are not of one width, so each of these lies otherwise to the seams between pages.
    for new in (3..10).map(|col| 4 * SIZE[0] + col) {
        let [x, y] = middle(new);
        let view = [x, y, 1.6, 90., 0.];
        let mut grown = bare_board(&gpu, &packet(None, new), (size, inland.clone()));
        let old = see(&gpu, &mut grown, view);
        grown.update(&gpu.device, &packet(Some(new), new)).unwrap();
        let mut fresh = bare_board(&gpu, &packet(Some(new), new), (size, inland.clone()));
        let [a, b] = [&mut grown, &mut fresh].map(|board| see(&gpu, board, view));
        let apart = |a: &image::RgbaImage, b: &image::RgbaImage, least: u8| {
            let pixels = a.enumerate_pixels().zip(b.pixels());
            let differ = pixels
                .filter(|((_, _, a), b)| a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) >= least));
            // How far to the side of the new hex, in map units.
            let far = |x: u32| (x as f32 / 2. - 360.).abs() / 1.6;
            differ.map(|((x, _, _), _)| far(x)).collect::<Vec<_>>()
        };
        // The case is the one meant: the paint changes past what the new land itself has painted again.
        let reach = apart(&old, &b, 4).into_iter().fold(0., f32::max);
        assert!(
            reach > 105.,
            "hex {new}: the paint changes only as far as {reach}"
        );
        let stale = apart(&a, &b, 2);
        let most = stale.iter().copied().fold(0., f32::max);
        assert!(
            stale.is_empty(),
            "hex {new}: {} old pixels, up to {most} off",
            stale.len()
        );
    }
}

/// A town's only road frays out on its square, and a road that goes on through the town does not.
#[test]
fn a_towns_only_road_frays_out_on_its_square() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = (SIZE[0] * SIZE[1]) as usize;
    let here = 4 * SIZE[0] + 5;
    let (size, _) = shores(&land(|_| true).1, 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let tiles = vec![("Grassland", true, 0); count];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let town = serde_json::json!([0, [{"tile": here, "id": 1, "tier": 1, "era": 1, "faction": null, "walls": 0, "approaches": 0, "burnt": 0}]]);
    let [x, y] = middle(here);
    // The ground alone, with no models on it. Roads leave the town by these sides, from the east clockwise. Straight down, 8
    // pixels to a unit.
    let look = |sides: &[usize]| {
        let mut board = bare_board(&gpu, &land.to_string(), (size, inland.clone()));
        board.update_cities(&town.to_string()).unwrap();
        let mut roads = vec![0; count];
        roads[here as usize] = sides.iter().fold(0, |all, e| all | 1 << e);
        board.update_roads(&roads).unwrap();
        see(&gpu, &mut board, [x, y, 4., 90., 0.])
    };
    let bare = look(&[]);
    let road = |picture: &image::RgbaImage, [x, y]: [u32; 2]| {
        let [a, b] = [picture, &bare].map(|p| p.get_pixel(x, y).0);
        (0..3).any(|i| a[i].abs_diff(b[i]) > 24)
    };
    // What two ways through the town share is the way in from the east, as far as the square.
    let through = [look(&[0, 2]), look(&[0, 4])];
    let way: Vec<_> = (400..1000)
        .flat_map(|x| (200..700).map(move |y| [x, y]))
        .filter(|&p| through.iter().all(|t| road(t, p)))
        .collect();
    let end = *way.iter().min_by_key(|p| p[0]).unwrap();
    let far = |p: &[u32; 2]| (p[0] as f32 - end[0] as f32).hypot(p[1] as f32 - end[1] as f32) / 8.;
    let only = look(&[0]);
    let left = |near: f32, to: f32| {
        let part: Vec<_> = way
            .iter()
            .filter(|p| (near..to).contains(&far(p)))
            .collect();
        assert!(part.len() > 200, "{} pixels of road at {near}", part.len());
        part.iter().filter(|p| road(&only, ***p)).count() as f32 / part.len() as f32
    };
    let [last, first] = [left(0., 5.), left(16., 99.)];
    println!(
        "the way in ends at {end:?}; {last} of its last stretch is road, {first} of its first"
    );
    assert!(first > 0.95, "only {first} of the way in is left");
    assert!(last < 0.6, "{last} of the road is left where it ends");
}

/// The sand of a beach takes the edge of a field with its hedges, wherever it is wide and wherever it is narrow. Sand looks the
/// same whether a farm lies under it or not, so a hedge stands on sand where the farm makes no difference to the paint.
#[test]
fn no_hedge_stands_on_the_sand_of_a_beach() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let farms: Vec<_> = (0..count)
        .map(|t| serde_json::json!({"tile": t, "kind": "Farm", "upgraded": false, "pillaged": false}))
        .collect();
    let farms = serde_json::json!([0, farms]).to_string();
    for (ground, shore) in [("Grassland", 300.), ("Plains", 520.), ("Desert", 420.)] {
        let tiles = vec![(ground, true, 0); count as usize];
        let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let start = |tilled: bool, packs: bool| {
            let make = if packs { small_board } else { bare_board };
            let mut board = make(&gpu, &land.to_string(), coast(shore));
            if tilled {
                board.update_improvements(&farms).unwrap();
            }
            board
        };
        let mut grown = start(true, true);
        see(&gpu, &mut grown, [shore, 240., 4., 90., 0.]);
        let hedges = grown.hedges();
        let (mut field, mut plain) = (start(true, false), start(false, false));
        let (mut near, mut on_sand) = (0, 0);
        for y in [60., 160., 260., 360., 460.] {
            // Straight down, 8 pixels to a unit.
            let [a, b] = [&mut field, &mut plain].map(|b| see(&gpu, b, [shore, y, 4., 90., 0.]));
            let here =
                |h: &&[f32; 2]| (h[1] - y).abs() < 50. && (shore - 30. ..shore).contains(&h[0]);
            for h in hedges.iter().filter(here) {
                let [px, py] =
                    [720. + 8. * (h[0] - shore), 450. + 8. * (h[1] - y)].map(|v| v as u32);
                let same = (px - 6..=px + 6).flat_map(|x| (py - 6..=py + 6).map(move |y| (x, y)));
                let same = same.filter(|&(x, y)| {
                    let [a, b] = [&a, &b].map(|p| p.get_pixel(x, y).0);
                    (0..3).all(|k| a[k].abs_diff(b[k]) <= 1)
                });
                near += 1;
                on_sand += usize::from(same.count() == 169);
            }
        }
        println!("{ground}: {near} bushes near the shore, {on_sand} of them on sand");
        assert!(near > 60 && on_sand == 0, "{ground}: {on_sand} of {near}");
    }
}

/// Two farms side by side are one stretch of fields, and a farm ends before any other land. Whatever comes beside a farm, it
/// looks as if it had always been there.
#[test]
fn farms_join_over_a_shared_edge() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = (SIZE[0] * SIZE[1]) as usize;
    let [here, next] = [4 * SIZE[0] + 5, 4 * SIZE[0] + 6];
    // The land north-west of the farms is not known.
    let dark = 3 * SIZE[0] + 4;
    let tiles: Vec<_> = (0..count as i32)
        .map(|i| (i != dark).then_some(("Grassland", true, 0)))
        .collect();
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []}).to_string();
    let known: Vec<bool> = (0..count).map(|i| i != dark as usize).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let start = || small_board(&gpu, &packet, (size, inland.clone()));
    let farms = |board: &mut Board, list: &[(i32, bool, bool)]| {
        let rows: Vec<_> = (list.iter())
            .map(|(t, upgraded, pillaged)| serde_json::json!({"tile": t, "kind": "Farm", "upgraded": upgraded, "pillaged": pillaged}))
            .collect();
        board.update_improvements(&serde_json::json!([0, rows]).to_string())
    };
    let [x, y] = middle(here);
    // Straight down, 8 pixels to a unit.
    let look = |board: &mut Board| see(&gpu, board, [x + 31., y, 4., 90., 0.]);
    let bare = look(&mut start());
    // How much of a strip along the line between two hexes, so many units from it, is no longer grass.
    let changed = |picture: &image::RgbaImage, across: f32| {
        let spots = (-10..=10).map(|k| [720. + 8. * across, 450. + 8. * k as f32]);
        let spots = spots.map(|p| p.map(|v| v as u32));
        let differ = spots.filter(|&[x, y]| {
            let [a, b] = [picture, &bare].map(|p| p.get_pixel(x, y).0);
            (0..3).any(|i| a[i].abs_diff(b[i]) > 12)
        });
        differ.count()
    };
    let mut grown = start();
    let mut unburnt = None;
    for list in [
        vec![(here, false, false)],
        vec![(here, false, false), (next, false, false)],
        vec![(here, false, false), (next, true, false)],
        vec![(here, false, false), (next, true, true)],
        vec![(here, false, false)],
    ] {
        farms(&mut grown, &list).unwrap();
        gpu.packs(&mut grown);
        let mut fresh = start();
        farms(&mut fresh, &list).unwrap();
        gpu.packs(&mut fresh);
        let [a, b] = [&mut grown, &mut fresh].map(look);
        let far = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| {
            a.0.iter().zip(b.0).any(|(a, b)| a.abs_diff(b) > 1)
        };
        let differ = a.pixels().zip(b.pixels()).filter(|p| far(*p)).count();
        assert_eq!(differ, 0, "{list:?} looks otherwise when it grew");
        // A shared plot must not carry the fire across the edge. Sample the fields
        // halfway from that edge to each farmyard, clear of the buildings.
        if list.last() == Some(&(next, true, false)) {
            unburnt = Some(a.clone());
        } else if list.last() == Some(&(next, true, true)) {
            let before = unburnt.as_ref().unwrap();
            let scorched = |x| {
                (390..510)
                    .filter(|&y| {
                        before.get_pixel(x, y)[1] > a.get_pixel(x, y)[1].saturating_add(35)
                    })
                    .count()
            };
            assert_eq!(scorched(720 - 128), 0, "fire spread to the other farm");
            assert!(scorched(720 + 128) > 60, "the raided field stayed green");
        }
        for across in [-2., 0., 2.] {
            let fields = changed(&a, across);
            if list.len() == 2 {
                assert!(
                    fields > 14,
                    "{list:?}: grass between farms, {across}: {fields}"
                );
            } else {
                assert!(
                    across <= 0. || fields == 0,
                    "a field spills over, {across}: {fields}"
                );
            }
        }
    }
    // Nobody is told of a farm on land the seat does not know.
    assert!(farms(&mut grown, &[(dark, false, false), (here, false, false)]).is_err());
}

/// Whether two pictures differ at a place by more than `least` in any of its colours.
fn differs(a: &image::RgbaImage, b: &image::RgbaImage, [x, y]: [u32; 2], least: u8) -> bool {
    let [a, b] = [a, b].map(|p| p.get_pixel(x, y).0);
    (0..3).any(|i| a[i].abs_diff(b[i]) > least)
}

/// A pillaged Lumber Mill burns where it stands, whichever way it is turned, and the open ground on the other side of its hex
/// stays green. A Pasture is its whole hex, and the fire ran over that in patches. The land they lie on shows through.
#[test]
fn a_raided_work_burns_where_it_stands_and_the_land_shows_through() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = (SIZE[0] * SIZE[1]) as usize;
    let pens = [3 * SIZE[0] + 3, 3 * SIZE[0] + 6, 5 * SIZE[0] + 4];
    let (size, _) = shores(&land(|_| true).1, 4., [0; 4]);
    let inland = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    // A diagonal road turns the second mill away from north. Three roads leave only the compact mill room in the third hex.
    let start = |ground: &str| {
        let tiles = vec![(ground, true, 0); count];
        let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = small_board(&gpu, &land.to_string(), (size, inland.clone()));
        let mut roads = vec![0; count];
        roads[pens[1] as usize] = 0b100100;
        roads[pens[2] as usize] = 0b010101;
        board.update_roads(&roads).unwrap();
        board
    };
    // Straight down, 8 pixels to a unit.
    let look = |board: &mut Board| {
        pens.map(|t| {
            let [x, y] = middle(t);
            see(&gpu, board, [x, y, 4., 90., 0.])
        })
    };
    let build = |board: &mut Board, kind: &str, pillaged: bool| {
        let rows = pens.map(|t| serde_json::json!({"tile": t, "kind": kind, "upgraded": false, "pillaged": pillaged}));
        let rows = serde_json::json!([0, rows]).to_string();
        board.update_improvements(&rows).unwrap();
        gpu.packs(board);
        look(board)
    };
    let darker = |a: &image::RgbaImage, b: &image::RgbaImage, [x, y]: [u32; 2]| {
        // All three colours together: a brown roof has hardly any blue to lose.
        let sum = |p: &image::RgbaImage| {
            p.get_pixel(x, y).0[..3]
                .iter()
                .map(|&c| u32::from(c))
                .sum::<u32>()
        };
        sum(a) > sum(b) + 54
    };
    // Squares two units across, by their middles, and the pixels of one.
    let squares: Vec<[f32; 2]> = (-18..18)
        .flat_map(|j| (-16..16).map(move |i| [i, j].map(|v| 2. * v as f32 + 1.)))
        .collect();
    let share = |[u, v]: [f32; 2], is: &dyn Fn([u32; 2]) -> bool| {
        let [x, y] = [720. + 8. * u, 450. + 8. * v].map(|p| p as u32 - 8);
        let all = (0..64).map(|k| [x + 2 * (k % 8), y + 2 * (k / 8)]);
        all.filter(|&p| is(p)).count() > 32
    };
    // A hex with its corners to the north and south.
    let out = |[u, v]: [f32; 2]| u.abs().max(0.5 * u.abs() + 0.866 * v.abs());
    let mut board = start("Grassland");
    let bare = look(&mut board);
    let whole = build(&mut board, "LumberMill", false);
    let raided = build(&mut board, "LumberMill", true);
    let mut sides = Vec::new();
    for (n, tile) in pens.into_iter().enumerate() {
        let within = squares.iter().copied().filter(|&at| out(at) < 26.);
        let work: Vec<_> = within
            .clone()
            .filter(|&at| share(at, &|p| differs(&bare[n], &whole[n], p, 14)))
            .collect();
        let away = |[u, v]: [f32; 2]| {
            let far = work.iter().map(|[a, b]| (u - a).hypot(v - b));
            far.fold(f32::MAX, f32::min)
        };
        let clear: Vec<_> = within.filter(|&at| away(at) > 10.).collect();
        // The one where three roads meet is a close one.
        assert!(
            work.len() > [100, 100, 30][n] && clear.len() > 60,
            "{tile}: {} and {}",
            work.len(),
            clear.len()
        );
        let burnt = |places: &[[f32; 2]]| {
            let burnt = places
                .iter()
                .filter(|&&at| share(at, &|p| darker(&whole[n], &raided[n], p)));
            burnt.count() as f32 / places.len() as f32
        };
        let [on, off] = [&work, &clear].map(|p| burnt(p));
        let spilt = (whole[n].enumerate_pixels())
            .filter(|&(x, y, _)| {
                out([(x as f32 - 720.) / 8., (y as f32 - 450.) / 8.]) > 33.
                    && darker(&whole[n], &raided[n], [x, y])
            })
            .count();
        let middle = [0, 1].map(|i| work.iter().map(|p| p[i]).sum::<f32>() / work.len() as f32);
        println!(
            "{tile}: the work lies about {middle:?}; {on} of it burnt, {off} of the clear ground, {spilt} pixels spilt"
        );
        assert!(on > 0.8, "{tile}: only {on} of the mill is burnt");
        assert!(off < 0.2, "{tile}: {off} of the clear ground is burnt");
        assert_eq!(spilt, 0, "{tile}: the burn runs over the hex's side");
        sides.push(middle);
    }
    let apart = |[a, b]: [f32; 2], [c, d]: [f32; 2]| (a - c).hypot(b - d);
    assert!(
        sides.iter().any(|&s| apart(s, sides[0]) > 8.),
        "every mill lies on the same side: {sides:?}"
    );
    // The burnt ground's own colour: warm, and redder where sand lies under the char than where grass does.
    let color = |whole: &image::RgbaImage, raided: &image::RgbaImage| {
        let dark = (whole.enumerate_pixels()).filter(|&(x, y, _)| darker(whole, raided, [x, y]));
        let (mut sum, mut n) = ([0.; 3], 0.);
        for (x, y, _) in dark {
            (0..3).for_each(|i| sum[i] += f32::from(raided.get_pixel(x, y).0[i]));
            n += 1.;
        }
        sum.map(|c| c / n)
    };
    let mut desert = start("Desert");
    let [before, after] = [false, true].map(|pillaged| build(&mut desert, "LumberMill", pillaged));
    let [grass, sand] = [color(&whole[0], &raided[0]), color(&before[0], &after[0])];
    println!("on grass {grass:?}, on sand {sand:?}");
    assert!(
        grass[0] > grass[2] && sand[0] > sand[2],
        "{grass:?} {sand:?}"
    );
    assert!(
        sand[0] - sand[1] > grass[0] - grass[1],
        "{grass:?} {sand:?}"
    );
    let [herded, empty] = [false, true].map(|pillaged| build(&mut board, "Pasture", pillaged));
    for (n, tile) in pens.into_iter().enumerate() {
        let field: Vec<_> = squares.iter().filter(|&&at| out(at) < 22.).collect();
        let burnt = (field.iter()).filter(|&&&at| share(at, &|p| darker(&herded[n], &empty[n], p)));
        let part = burnt.count() as f32 / field.len() as f32;
        println!("{tile}: {part} of the pasture burnt");
        assert!((0.25..0.9).contains(&part), "{tile}: {part}");
    }
}

/// Its shore can bring a little land into a sea hex while the hex it belongs to is still unexplored.
#[test]
fn land_with_no_known_land_beside_it_is_not_black() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let sea = 5 * SIZE[0] + 6;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| (i == sea).then_some(("Coast", true, 0)))
        .collect();
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let (size, texels) = shores(&land(|_| true).1, 0., [0; 4]);
    let dry = [248, 0, 90, 0].repeat(texels.len() / 4);
    let mut board = small_board(&gpu, &packet.to_string(), (size, dry));
    let [x, y] = middle(sea);
    let picture = see(&gpu, &mut board, [x, y, 1.25, 90., 0.]);
    // The middle of the picture, well inside the hex.
    let mut middle = (690..750).flat_map(|x| (420..480).map(move |y| (x, y)));
    let dark = middle.find(|&(x, y)| picture.get_pixel(x, y)[0] < 90);
    assert_eq!(dark, None);
}

/// A map all of one terrain without a river, with what the seat knows of each hex: nothing, or whether it has it in sight.
/// `under` is on every texel of a hex it does not know, right up to its edge.
fn plain(gpu: &Gpu, terrain: &str, sight: impl Fn(i32) -> Option<bool>, under: [u8; 4]) -> Board {
    let size = shore_size();
    let here = if terrain == "Coast" { 8 } else { 248 };
    let texel = |at: u32| {
        let x = 2. * (at % size[0]) as f32 + 1. - 62.353_83 / 2.;
        let y = 2. * (at / size[0]) as f32 + 1. - 36.;
        let away = |t: &i32| (middle(*t)[0] - x).hypot(middle(*t)[1] - y);
        let on = (0..SIZE[0] * SIZE[1]).min_by(|a, b| away(a).total_cmp(&away(b)));
        sight(on.unwrap()).map_or(under, |_| [here, 0, 90, 0])
    };
    let texels = (0..size[0] * size[1]).flat_map(texel).collect();
    bare_board(gpu, &one_terrain(terrain, sight), (size, texels))
}

fn one_terrain(terrain: &str, sight: impl Fn(i32) -> Option<bool>) -> String {
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| sight(t).map(|live| (terrain, live, 0)))
        .collect();
    serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []})
        .to_string()
}

/// The fog lies deepest over bare sea. What is under it there changes no pixel either, however wide it fades.
#[test]
fn unseen_land_under_the_edge_of_the_sea_changes_no_pixel() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let sight = |t: i32| (t * 7 % 11 > 2 && t % SIZE[0] < 12).then_some(t % 3 != 0);
    let mut boards = [[0, 0, 0, 0], [255, 255, 255, 255], [128, 200, 30, 90]]
        .map(|under| plain(&gpu, "Coast", sight, under));
    for view in VIEWS {
        let [first, rest @ ..] = boards.each_mut().map(|b| see(&gpu, b, view));
        for (k, other) in rest.iter().enumerate() {
            let differ = first.pixels().zip(other.pixels()).filter(|(a, b)| a != b);
            assert_eq!(differ.count(), 0, "{view:?} tells of unknown land ({k})");
        }
    }
}

/// A road that goes out of sight pales with the land it lies in, not at the side of the hex.
#[test]
fn a_road_goes_softly_out_of_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tile = 4 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let side = x + 62.353_83 / 2.;
    let mut roads = vec![0; (SIZE[0] * SIZE[1]) as usize];
    // East out of one hex and west out of the next.
    (roads[tile as usize], roads[tile as usize + 1]) = (0b1001, 0b1001);
    for terrain in ["Grassland", "Desert"] {
        let gone = |t: i32| Some(t % SIZE[0] <= tile % SIZE[0]);
        let mut boards = [
            &(|_| Some(true)) as &dyn Fn(i32) -> _,
            &|_| Some(false),
            &gone,
        ]
        .map(|sight| plain(&gpu, terrain, sight, [0; 4]));
        let [live, old, both] = boards.each_mut().map(|b| {
            b.update_roads(&roads).unwrap();
            see(&gpu, b, [side, y, 4.8, 90., 0.])
        });
        // How far the road has gone from in sight to remembered, in a strip a unit wide, so many units past the side.
        let at = |past: f32| {
            let [mut on, mut all] = [0.; 2];
            for i in 0..9 {
                for j in -10..=10 {
                    let [px, py] = [720. + past * 9.6 + i as f32 - 4., 450. + j as f32];
                    let stroke = (side + y + (px - 720. + py - 450.) / 9.6) / 8.;
                    if (stroke - stroke.round()).abs() * 8. < 1. {
                        continue;
                    }
                    on += apart(&live, &both, px as u32, py as u32);
                    all += apart(&live, &old, px as u32, py as u32);
                }
            }
            on / all
        };
        let line = [-14., -1.5, -0.5, 0.5, 1.5, 14.].map(at);
        println!("{terrain}: the road is remembered {line:?}");
        assert!(line[0] < 0.1 && line[5] > 0.9, "{terrain}: {line:?}");
        // It goes on past the side at the pace it had before it.
        let pace = (line[2] - line[1]).max(line[4] - line[3]);
        assert!(line[3] - line[2] < pace + 0.04, "{terrain}: {line:?}");
    }
}

/// However little is known round it, the middle of a known hex is clear of fog on land and nearly so on bare sea.
#[test]
fn the_middle_of_a_known_hex_is_clear_of_fog() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // Hexes that know all their neighbours, some of them or none.
    let alone = |t: i32| (t % SIZE[0] % 3 == 1 && t / SIZE[0] % 2 == 1).then_some(true);
    let some = |t: i32| (t * 7 % 11 > 4).then_some(true);
    for (terrain, most) in [("Grassland", 0.02), ("Coast", 0.11)] {
        let mut boards = [
            plain(&gpu, terrain, |_| Some(true), [0; 4]),
            plain(&gpu, terrain, |_| None, [0; 4]),
            plain(&gpu, terrain, alone, [0; 4]),
            plain(&gpu, terrain, some, [0; 4]),
        ];
        let view = [380., 240., 1.25, 90., 0.];
        let [clear, fog, holes @ ..] = boards.each_mut().map(|b| see(&gpu, b, view));
        for (picture, known) in holes.iter().zip([&alone as &dyn Fn(i32) -> _, &some]) {
            let mut worst = (0., 0);
            let mut n = 0;
            for t in (0..SIZE[0] * SIZE[1]).filter(|&t| known(t).is_some()) {
                let at = [0, 1].map(|i| [720., 450.][i] + (middle(t)[i] - view[i]) * 2.5);
                if !(20. ..1420.).contains(&at[0]) || !(20. ..880.).contains(&at[1]) {
                    continue;
                }
                let [x, y] = at.map(|v| v as u32);
                let near = || (x - 8..=x + 8).flat_map(|x| (y - 8..=y + 8).map(move |y| (x, y)));
                let far = |a, b| near().map(|(x, y)| apart(a, b, x, y)).sum::<f32>();
                let veil = far(picture, &clear) / far(&fog, &clear);
                worst = if veil > worst.0 { (veil, t) } else { worst };
                n += 1;
            }
            println!(
                "{terrain}: {n} hexes, at most {} of fog on {}",
                worst.0, worst.1
            );
            assert!(n > 5 && worst.0 <= most, "{terrain}: {worst:?} of {n}");
        }
    }
}

/// A hex that goes out of sight is washed and misted as if all round it were, also alone, and the ground beside it goes over
/// into it softly. Both are painted anew when it goes and when it comes back.
#[test]
fn a_lone_remembered_hex_is_washed_and_its_neighbours_are_painted_with_it() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tile = 4 * SIZE[0] + 6;
    let [x, y] = middle(tile);
    for terrain in ["Grassland", "Desert", "Coast"] {
        let seen = |_| Some(true);
        let gone = |t: i32| Some(t != tile);
        let mut boards = [
            plain(&gpu, terrain, seen, [0; 4]),
            plain(&gpu, terrain, |_| Some(false), [0; 4]),
            plain(&gpu, terrain, gone, [0; 4]),
        ];
        let view = [x, y, 2.4, 90., 0.];
        let [live, old, alone] = boards.each_mut().map(|b| see(&gpu, b, view));
        // How far it has gone from in sight to remembered, in a ring so many units from its middle.
        let ring = |far: f32| {
            let at = (0..360).map(|k| {
                let (sin, cos) = (k as f32).to_radians().sin_cos();
                let [x, y] = [720. + far * 4.8 * cos, 450. + far * 4.8 * sin].map(|v| v as u32);
                let to = |a, b| apart(a, b, x, y);
                [to(&live, &alone), to(&live, &old)]
            });
            let [on, all] = at.fold([0.; 2], |s, a| [s[0] + a[0], s[1] + a[1]]);
            on / all
        };
        let rings = [4., 12., 20., 26., 31., 36., 42., 61.].map(ring);
        println!("{terrain}: remembered {rings:?}");
        assert!(rings[0] > 0.97 && rings[1] > 0.9, "{terrain}: {rings:?}");
        assert!(rings[7] < 0.02, "{terrain}: {rings:?}");
        // No step anywhere: at its sides it is on its way.
        let steps = rings.windows(2).map(|r| r[0] - r[1]);
        assert!(steps.fold(0., f32::max) < 0.5, "{terrain}: {rings:?}");
        assert!((0.2..0.8).contains(&rings[4]), "{terrain}: {rings:?}");
        // The board that saw it go shows what a new one does, and so does it when the hex comes back.
        for (sight, as_new) in [(&gone as &dyn Fn(i32) -> _, &alone), (&seen, &live)] {
            boards[0]
                .update(&gpu.device, &one_terrain(terrain, sight))
                .unwrap();
            let picture = see(&gpu, &mut boards[0], view);
            assert_eq!(
                differ(&picture, as_new, 0),
                0,
                "{terrain}: old paint is left"
            );
        }
    }
}

/// The trodden ground of a town goes out of sight with the land it lies in, whether it shows its look from close by or not.
#[test]
fn a_near_town_goes_out_of_sight_as_its_land_does() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tile = 4 * SIZE[0] + 6;
    let [x, y] = middle(tile);
    let city = serde_json::json!([0, [{"tile": tile, "id": 1, "tier": 3, "era": 1, "faction": null, "walls": 0, "approaches": 0, "burnt": 0}]]);
    // The town alone in sight, and all in sight but the town.
    for own in [true, false] {
        let alone = |t: i32| Some((t == tile) == own);
        let mut boards = [
            plain(&gpu, "Grassland", |_| Some(true), [0; 4]),
            plain(&gpu, "Grassland", |_| Some(false), [0; 4]),
            plain(&gpu, "Grassland", alone, [0; 4]),
        ];
        for board in &mut boards {
            board.update_cities(&city.to_string()).unwrap();
            gpu.install(board, &["town-ancient".into(), "town-ancient-close".into()]);
        }
        let [far, near] = [false, true].map(|close| {
            let [live, old, alone] = boards.each_mut().map(|board| {
                board.close_ups = close;
                see(&gpu, board, [x, y, 4.8, 90., 0.])
            });
            // How far the ground has gone from in sight to remembered in the six corners of the hex, where that starts before
            // the look from close by wears off. The strokes over remembered land are left out.
            let mut all = vec![];
            for k in 0..240 {
                let angle = 30. + 60. * (k % 6) as f32 + 0.4 * (k / 6 - 20) as f32;
                let (sin, cos) = angle.to_radians().sin_cos();
                for out in [27., 28., 29., 30., 31.] {
                    let [a, b] = [out * cos, out * sin];
                    let stroke = (x + y + a + b) / 8.;
                    if (stroke - stroke.round()).abs() * 8. < 1. {
                        continue;
                    }
                    let [px, py] = [720. + 9.6 * a, 450. + 9.6 * b].map(|v| v as u32);
                    let whole = apart(&live, &old, px, py);
                    if whole > 8. {
                        all.push(apart(&live, &alone, px, py) / whole);
                    }
                }
            }
            all.sort_by(f32::total_cmp);
            assert!(all.len() > 500, "only {} places", all.len());
            // Houses go with their town, all or nothing, so they stand at one end of the row.
            all[all.len() * if own { 4 } else { 1 } / 5]
        });
        println!("own {own}: remembered {far} from further off, {near} from close by");
        assert!((0.05..0.95).contains(&far), "own {own}: {far}");
        assert!((far - near).abs() < 0.1, "own {own}: {far} and {near}");
    }
}

/// How many pixels differ by more than rounding, from this row of the picture down.
fn differ(a: &image::RgbaImage, b: &image::RgbaImage, from: u32) -> usize {
    a.enumerate_pixels()
        .zip(b.pixels())
        .filter(|((_, y, a), b)| *y >= from && (0..3).any(|k| a[k].abs_diff(b[k]) > 1))
        .count()
}

/// Where land in sight meets remembered land, a hex that goes out of sight changes the paint far beyond its own sides. All of it
/// is painted anew (`SIGHT_REACH` in board.rs).
#[test]
fn no_old_paint_is_left_far_from_a_hex_that_goes_out_of_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // The finest pages are 24 units wide. Here one begins 44 units below the middle of the hex.
    let tile = 6 * SIZE[0] + 6;
    let [x, y] = middle(tile);
    let before = |t: i32| Some(t == tile || middle(t)[0] > x + 1.);
    let after = |t: i32| Some(middle(t)[0] > x + 1.);
    let mut boards =
        [&before as &dyn Fn(i32) -> _, &after].map(|sight| plain(&gpu, "Grassland", sight, [0; 4]));
    let view = [x, y + 40., 4.8, 90., 0.];
    let [old, new] = boards.each_mut().map(|b| see(&gpu, b, view));
    // From 45 units below the middle of the hex.
    let far = differ(&old, &new, 450 + 48);
    println!("{far} pixels change more than 45 units away");
    assert!(far > 1000, "only {far} pixels change that far away");
    boards[0]
        .update(&gpu.device, &one_terrain("Grassland", after))
        .unwrap();
    let picture = see(&gpu, &mut boards[0], view);
    assert_eq!(differ(&picture, &new, 0), 0, "old paint is left");
}

/// Remembered land looks plainly different from the same land in sight.
#[test]
fn remembered_land_is_not_mistaken_for_land_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut boards = [true, false].map(|live| {
        let (packet, known) = land(|_| live);
        small_board(&gpu, &packet, shores(&known, 1e9, [0; 4]))
    });
    let [live, old] = boards.each_mut().map(|b| see(&gpu, b, VIEWS[0]));
    let color = |p: &image::Rgba<u8>| {
        i32::from(*p.0[..3].iter().max().unwrap()) - i32::from(*p.0[..3].iter().min().unwrap())
    };
    let light = |p: &image::Rgba<u8>| p.0[..3].iter().map(|&v| i32::from(v)).sum::<i32>() / 3;
    let (mut vivid, mut faded, mut paler, mut n) = (0, 0, 0, 0);
    for (a, b) in live.pixels().zip(old.pixels()).filter(|(a, b)| a != b) {
        (vivid, faded, n) = (vivid + color(a), faded + color(b), n + 1);
        paler += light(b) - light(a);
    }
    let [vivid, faded, paler] = [vivid, faded, paler].map(|v| v as f32 / n as f32);
    println!("color {vivid} in sight, {faded} remembered and {paler} paler");
    assert!(n > 400_000, "only {n} pixels differ");
    // Its grass is still green and its sea blue, but never as strong as in sight.
    assert!((0.3..0.75).contains(&(faded / vivid)));
    assert!(paler > 6.);
}

/// A publicly visible wonder on an unknown hex never picks up valley fog or a seam from neighbouring live or remembered hexes.
#[test]
fn a_wonder_on_unknown_land_takes_no_valley_fog_from_neighbours() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let spot = 4 * SIZE[0] + 6;
    let [x, y] = middle(spot);
    let make = |mixed: bool| {
        let sight = move |t: i32| {
            let (c, r) = (t % SIZE[0], t / SIZE[0]);
            if t == spot || c > 6 {
                return None;
            }
            Some(!mixed || r < 4)
        };
        let size = shore_size();
        let mut b = small_board(
            &gpu,
            &one_terrain("Grassland", sight),
            (size, [248u8, 0, 90, 0].repeat((size[0] * size[1]) as usize)),
        );
        b.update_landmarks(&serde_json::json!([0, [[spot, "VenetianArsenal", 0]]]).to_string())
            .unwrap();
        gpu.packs(&mut b);
        see(&gpu, &mut b, [x, y, 3., 70., 0.])
    };
    let all_live_around = make(false);
    let mixed_around = make(true);
    // Inside the wonder's own footprint (centered at 720, 450), neighbouring remembered land must not bleed across it.
    let mut changed = 0usize;
    for py in 350..=550 {
        for px in 620..=820 {
            let a = all_live_around.get_pixel(px, py);
            let b = mixed_around.get_pixel(px, py);
            if (0..3).any(|k| a[k].abs_diff(b[k]) > 1) {
                changed += 1;
            }
        }
    }
    assert_eq!(
        changed, 0,
        "wonder on unknown land changed {changed} pixels when neighbour visibility changed"
    );
}

/// Zooming across a town's close-up threshold never turns surrounding ground solid black on live, remembered, or mixed land.
#[test]
fn a_town_ground_never_turns_black_across_zoom_changes() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let size = [960, 600];
    let dark = |img: &image::RgbaImage| {
        img.pixels()
            .filter(|p| p[0] < 8 && p[1] < 8 && p[2] < 8)
            .count()
    };
    let (_, known) = land(|_| true);
    let tiles: Vec<i32> = (0..known.len() as i32)
        .filter(|&t| known[t as usize])
        .step_by(3)
        .take(6)
        .collect();
    for (mode, sight) in [
        ("live", &(|_| true) as &dyn Fn(i32) -> bool),
        ("remembered", &(|_| false)),
        ("half", &(|t| t % SIZE[0] < SIZE[0] / 2)),
    ] {
        let (packet, _) = land(sight);
        let shore = shores(&known, 4., [128, 0, 0, 0]);
        for &tile in &tiles {
            let mut b = small_board(&gpu, &packet, shore.clone());
            b.update_cities(
                &serde_json::json!([0, [(tile, 10, 1, 1, "Rome", 1, 1, 0)]]).to_string(),
            )
            .unwrap();
            gpu.packs(&mut b);
            for (from, to) in [(4., 1.601), (1.601, 1.), (1., 2.), (2., 1.25), (1.25, 3.)] {
                b.set_view(middle(tile), from, 50., 0., [480., 300.])
                    .unwrap();
                gpu.finer(&mut b, size);
                gpu.picture(&mut b, size);
                b.set_view(middle(tile), to, 50., 0., [480., 300.]).unwrap();
                gpu.finer(&mut b, size);
                let counts: Vec<_> = (0..4).map(|_| dark(&gpu.picture(&mut b, size))).collect();
                let lo = *counts.iter().min().unwrap();
                let hi = *counts.iter().max().unwrap();
                assert!(
                    hi <= lo + 40 && lo <= 300,
                    "{mode} tile {tile} {from}->{to}: dark pixels in four frames {counts:?}"
                );
            }
        }
    }
}

/// The fog over a hole in the known land and off the map is the one that lies where nothing is known at all, so it tells
/// nothing of the land round it. Known land goes into it softly, all the way by its edge.
#[test]
fn known_land_fades_into_the_same_fog_everywhere() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packet, known) = land(|_| true);
    let mut none: serde_json::Value = serde_json::from_str(&packet).unwrap();
    none["tiles"] = vec![(); known.len()].into();
    let mut boards =
        [packet, none.to_string()].map(|p| small_board(&gpu, &p, shores(&known, 1e9, [0; 4])));
    // How far from fog each of these places is, where the picture shows it. Straight down only.
    let mut apart = |view: [f32; 5], places: &[[f32; 2]]| {
        let [land, fog] = boards.each_mut().map(|b| see(&gpu, b, view));
        let at = |&[x, y]: &[f32; 2]| {
            let scale = 2. * view[2];
            let at = [720. + (x - view[0]) * scale, 450. + (y - view[1]) * scale].map(|v| v as i32);
            let on = (20..1420).contains(&at[0]) && (20..880).contains(&at[1]);
            on.then(|| {
                let [a, b] = [&land, &fog].map(|p| p.get_pixel(at[0] as u32, at[1] as u32).0);
                (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum::<f32>() / 3.
            })
        };
        places.iter().filter_map(at).collect::<Vec<_>>()
    };
    let holes: Vec<_> = (0..known.len())
        .filter(|&t| !known[t])
        .map(|t| middle(t as i32))
        .collect();
    // Past the top of the map, and well past it.
    let outside: Vec<_> = (100..700)
        .flat_map(|x| [-45., -80., -140.].map(|y| [x as f32, y]))
        .collect();
    let edge = [380., 0., 1.25, 90., 0.];
    for (name, view, places, least) in [
        ("over a hole", VIEWS[0], &holes, 10),
        ("over a hole by the edge", edge, &holes, 5),
        ("off the map", edge, &outside, 1500),
    ] {
        let all = apart(view, places);
        assert!(all.len() > least, "{name}: only {} places", all.len());
        let worst = all.into_iter().fold(0., f32::max);
        assert!(worst < 2.5, "the fog {name} is {worst} off");
    }
    // Along the sides of known hexes to the east that face a hole: how far from fog, so many units in from the edge.
    let inside = |deep: f32| {
        let row = |t: usize| t as i32 / SIZE[0];
        let sides = (0..known.len() - 1)
            .filter(|&t| known[t] && !known[t + 1] && row(t) == row(t + 1))
            .flat_map(|t| (-14..=14).map(move |s| (middle(t as i32), s as f32)));
        let all: Vec<_> = sides.map(|([x, y], s)| [x + 31.18 - deep, y + s]).collect();
        let all = apart(VIEWS[0], &all);
        assert!(all.len() > 200, "{} places", all.len());
        all.iter().sum::<f32>() / all.len() as f32
    };
    let steps = [0.5, 5.5, 8., 11.].map(inside);
    assert!(steps[0] < 6., "{steps:?}");
    assert!(steps[3] > 40., "{steps:?}");
    assert!(steps.is_sorted_by(|a, b| a + 5. < *b), "{steps:?}");
}

/// Land just found comes out of the fog in a moment. Until then the fog lies on it as it did before, never thinner than the
/// rules allow, and nothing on the way tells of land that is still unknown. A stopped clock and another seat show it at once.
#[test]
fn land_just_found_comes_softly_out_of_the_fog() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (d, q) = (&gpu.device, &gpu.queue);
    let (packet, known) = land(|_| true);
    let mut old: serde_json::Value = serde_json::from_str(&packet).unwrap();
    let away = |t: i32| (middle(t)[0] - 380.).hypot(middle(t)[1] - 240.);
    let found: Vec<i32> = (0..SIZE[0] * SIZE[1])
        .filter(|&t| known[t as usize] && away(t) < 100.)
        .collect();
    assert!(found.len() > 5);
    for &t in &found {
        old["tiles"][t as usize] = serde_json::Value::Null;
    }
    let old = old.to_string();
    let under = [[0, 0, 0, 0], [255, 255, 255, 255]].map(|under| shores(&known, 4., under));
    let (size, view) = ([1440, 900], VIEWS[0]);
    let look = |board: &mut Board, [x, y, zoom, lean, turn]: [f32; 5]| {
        board.set_view([x, y], zoom, lean, turn, [720., 450.]);
    };
    let mut asks = small_board(&gpu, &packet, under[0].clone());
    look(&mut asks, view);
    // Every board has the same packs, and has shown the old land.
    let start = |k: usize, view| {
        let mut board = small_board(
            &gpu,
            &packet.replace("\"seat\":0", "\"seat\":7"),
            under[k].clone(),
        );
        board.update(d, &old).unwrap();
        let (size, texels) = &under[k];
        board
            .update_shores(d, q, *size, [0, 0, size[0], size[1]], texels)
            .unwrap();
        look(&mut board, view);
        assert!(!board.painting() || !board.paint_ground(d, q, [1440, 900], 1.));
        board
    };
    let shot = |board: &mut Board, seconds| gpu.picture_at(board, size, seconds);
    let mut board = start(0, view);
    let before = shot(&mut board, 1.);
    assert!(!board.painting(), "another seat's land comes softly");
    board.update(d, &packet).unwrap();
    // How far each picture is from the one it started as and the one it ends as, over the middles of the new land.
    let places: Vec<_> = (found.iter())
        .flat_map(|&t| [-12., 0., 12.].map(|e| [middle(t)[0] + e, middle(t)[1]]))
        .map(|[x, y]| [720. + (x - view[0]) * 2.5, 450. + (y - view[1]) * 2.5].map(|v| v as u32))
        .collect();
    let far = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let sum: f32 = places.iter().map(|&[x, y]| apart(a, b, x, y)).sum();
        sum / places.len() as f32
    };
    let first = shot(&mut board, 5.);
    assert!(board.painting(), "no frame follows the first");
    assert!(
        far(&first, &before) < 2.5,
        "it shows at once: {}",
        far(&first, &before)
    );
    let way = [5.1, 5.2, 5.3].map(|seconds| shot(&mut board, seconds));
    let last = shot(&mut board, 5.8);
    assert!(!board.painting(), "it never ends");
    let open = far(&before, &last);
    assert!(open > 40., "{open}");
    let cover: Vec<_> = [&first]
        .into_iter()
        .chain(&way)
        .map(|p| far(p, &last))
        .collect();
    // The fog's edge draws in from the sides, so the middles clear only once it gets there.
    assert!(cover.is_sorted_by(|a, b| a >= b), "{cover:?}");
    assert!(
        (cover.iter()).any(|c| (0.05 * open..0.95 * open).contains(c)),
        "{cover:?}, {open}"
    );
    // It ends as the land that was always known.
    let differ = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let near = |(a, b): (&image::Rgba<u8>, &image::Rgba<u8>)| {
            a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) < 2)
        };
        a.pixels().zip(b.pixels()).filter(|p| !near(*p)).count()
    };
    // A board that grew may round a few pixels another way. Any fog left on one hex would change thousands.
    assert!(differ(&last, &shot(&mut asks, 5.8)) < 100);
    // On a stopped clock it shows at once.
    let mut still = start(0, view);
    shot(&mut still, 1.);
    still.update(d, &packet).unwrap();
    assert!(differ(&shot(&mut still, 0.), &shot(&mut asks, 0.)) < 100);
    assert!(!still.painting());
    // A faint mark of the page's shows on the new land from the first frame, while the fog still hides the ground.
    still.update(d, &old).unwrap();
    shot(&mut still, 5.);
    still.update(d, &packet).unwrap();
    let page = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([97, 0, 0, 97]));
    let (corner, whole) = ([380. - 512., 240. - 512.], [1024.; 2]);
    let send = |to: TexelCopyTextureInfo| gpu.send(to, &page);
    still
        .install_page(d, q, [1024; 2], corner, whole, send)
        .unwrap();
    // At rest, stone and the fog of what is still unknown take it from a few places.
    let mut marked = |seconds| -> Vec<bool> {
        let picture = shot(&mut still, seconds);
        let red = |&[x, y]: &[u32; 2]| {
            let [r, g, ..] = picture.get_pixel(x, y).0;
            r.saturating_sub(g) > 60
        };
        places.iter().map(red).collect()
    };
    let (first, rest) = (marked(5.1), marked(6.));
    assert!(!still.painting());
    assert!(rest.iter().filter(|&&red| red).count() * 2 > rest.len());
    assert!(
        first.iter().zip(&rest).all(|(first, rest)| first >= rest),
        "the fog hides the page's marks: {first:?}, at rest {rest:?}"
    );
    println!("marked {first:?}, at rest {rest:?}");
    // What lies under land that is still unknown changes no pixel on the way.
    for view in [VIEWS[1], VIEWS[2]] {
        let mut boards = [0, 1].map(|k| start(k, view));
        for board in &mut boards {
            shot(board, 1.);
            board.update(d, &packet).unwrap();
        }
        for seconds in [5., 5.15, 5.3] {
            let [a, b] = boards.each_mut().map(|b| shot(b, seconds));
            assert!(boards[0].painting());
            assert!(
                a == b,
                "{view:?} at {seconds}: {} pixels tell",
                differ(&a, &b)
            );
        }
    }
}

/// How far apart two pictures are at a pixel, from 0 to 255.
fn apart(a: &image::RgbaImage, b: &image::RgbaImage, x: u32, y: u32) -> f32 {
    let [a, b] = [a, b].map(|p| p.get_pixel(x, y).0);
    (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum::<f32>() / 3.
}

/// Known land south of the unknown, with hexes that jut out into it, and the board that knows nothing. The land is
/// `terrain` of its hexes, all with rivers on their east and west sides.
fn frontier(terrain: impl Fn(i32) -> &'static str) -> ([String; 2], Vec<bool>) {
    let known: Vec<bool> = (0..SIZE[0] * SIZE[1])
        .map(|t| t / SIZE[0] > 3 || (t / SIZE[0] == 3 && t % 4 == 1))
        .collect();
    let tiles = |all: bool| -> Vec<_> {
        let tile = |t: i32| (all && known[t as usize]).then(|| (terrain(t), true, 0b1001));
        (0..SIZE[0] * SIZE[1]).map(tile).collect()
    };
    let packet = |all| {
        serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles(all), "wonders": []}).to_string()
    };
    ([true, false].map(packet), known)
}

/// Land beside the unknown can still be told where the page draws its resource: north of the middle, `medallionSlots` in
/// resourceIcons.ts. So can the sea round a work.
#[test]
fn a_known_edge_hex_shows_its_land_under_its_medallion() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let row = SIZE[0] as usize;
    for terrain in ["Grassland", "Coast"] {
        let (packets, known) = frontier(|_| terrain);
        let mut boards = packets.map(|p| small_board(&gpu, &p, shores(&known, 1e9, [0; 4])));
        if terrain == "Coast" {
            // Without their models: this is about the sea under them.
            let pens: Vec<_> = (0..known.len())
                .filter(|&t| known[t])
                .map(|t| serde_json::json!({"tile": t, "kind": "FishingBoats", "upgraded": true, "pillaged": false}))
                .collect();
            let pens = serde_json::json!([0, pens]).to_string();
            boards[0].update_improvements(&pens).unwrap();
        }
        let view = [380., 190., 1.25, 90., 0.];
        let [land, fog] = boards.each_mut().map(|b| see(&gpu, b, view));
        let edge =
            (2 * row..5 * row).filter(|&t| known[t] && !(known[t - row] && known[t - row + 1]));
        let mut seen = 0;
        for tile in edge {
            let [x, y] = middle(tile as i32);
            let at = [
                720. + (x - view[0]) * 2.5,
                450. + (y - 0.62 * 36. - view[1]) * 2.5,
            ];
            if !(20. ..1420.).contains(&at[0]) {
                continue;
            }
            let [x, y] = at.map(|v| v as u32);
            let near = (x - 10..=x + 10).flat_map(|x| (y - 10..=y + 10).map(move |y| (x, y)));
            let all: Vec<_> = near.map(|(x, y)| apart(&land, &fog, x, y)).collect();
            let mean = all.iter().sum::<f32>() / all.len() as f32;
            println!("medallion on {terrain} {tile}: {mean}");
            assert!(mean > 20., "{terrain} {tile}: only {mean} off the fog");
            seen += 1;
        }
        assert!(seen > 8, "only {seen} hexes");
    }
}

/// Hedges, tufts and reeds go into the fog with the ground they stand on: where that is all fog, nothing stands out of it.
#[test]
fn small_growth_goes_into_the_fog_with_its_ground() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // Farms, and beds of reeds in the desert between them.
    let farm = |t: i32| t % 2 == 1;
    let (packets, known) = frontier(|t| if farm(t) { "Grassland" } else { "Desert" });
    let farms: Vec<_> = (0..known.len() as i32)
        .filter(|&t| known[t as usize] && farm(t))
        .map(|t| serde_json::json!({"tile": t, "kind": "Farm", "upgraded": false, "pillaged": false}))
        .collect();
    let farms = serde_json::json!([0, farms]).to_string();
    // With what grows, and with bare ground.
    let [mut grown, mut bare] = [true, false].map(|all| {
        let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
        gpu.grounds(&mut board);
        board.update(&gpu.device, &packets[0]).unwrap();
        let (size, texels) = shores(&known, 1e9, [0; 4]);
        let whole = [0, 0, size[0], size[1]];
        board
            .update_shores(&gpu.device, &gpu.queue, size, whole, &texels)
            .unwrap();
        board.update_improvements(&farms).unwrap();
        let mut packs = board.packs_wanted();
        for name in ["trees", "tufts"] {
            assert!(packs.iter().any(|p| p == name), "{packs:?}");
        }
        packs.retain(|p| all || (p != "trees" && p != "tufts"));
        gpu.install(&mut board, &packs);
        board
    });
    let mut none = small_board(&gpu, &packets[1], shores(&known, 1e9, [0; 4]));
    let (mut hidden, mut plants, mut out) = (0, 0, 0);
    for x in [150., 380., 610.] {
        let view = [x, 185., 2.4, 90., 0.];
        let [grown, bare, fog] = [&mut grown, &mut bare, &mut none].map(|b| see(&gpu, b, view));
        for (x, y) in (0..1440).flat_map(|x| (0..900).map(move |y| (x, y))) {
            plants += u32::from(apart(&grown, &bare, x, y) > 25.);
            // Fog all through, on land the seat knows.
            let place = [
                view[0] + (x as f32 - 720.) / 4.8,
                view[1] + (y as f32 - 450.) / 4.8,
            ];
            let own = |t: &i32| (middle(*t)[0] - place[0]).hypot(middle(*t)[1] - place[1]) < 31.;
            if apart(&bare, &fog, x, y) < 1.5
                && (0..known.len() as i32)
                    .filter(own)
                    .any(|t| known[t as usize])
            {
                hidden += 1;
                out += u32::from(apart(&grown, &fog, x, y) > 12.);
            }
        }
    }
    println!("{plants} pixels of plants, {hidden} of fog on known land, {out} stand out");
    assert!(
        plants > 20_000 && hidden > 10_000,
        "{plants} of plants, {hidden} of fog"
    );
    assert!(out < 20, "plants stand out of the fog at {out} places");
}

/// A wood with borders through it goes into the fog with its ground, the undergrowth along them too.
#[test]
fn a_wood_with_a_border_goes_into_the_fog_with_its_ground() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let (packets, known) = frontier(|_| "Forest");
    let shore = || shores(&known, 1e9, [0; 4]);
    let mut none = small_board(&gpu, &packets[1], shore());
    // A line between every two known hexes side by side.
    let line = |t: usize| {
        let side = |e: i32, n: usize| u8::from(known[t] && known.get(n) == Some(&true)) << e;
        side(0, t + 1) | side(3, t.wrapping_sub(1))
    };
    let lines: Vec<u8> = (0..known.len()).map(line).collect();
    let [mut grown, mut open] = [&lines, &vec![0; known.len()]].map(|borders| {
        let mut board = small_board(&gpu, &packets[0], shore());
        board.update_borders(borders).unwrap();
        gpu.packs(&mut board);
        board
    });
    let (mut hidden, mut changed, mut out) = (0, 0, 0);
    for x in [150., 380., 610.] {
        let view = [x, 185., 2.4, 90., 0.];
        let [grown, open, fog] = [&mut grown, &mut open, &mut none].map(|b| see(&gpu, b, view));
        for (x, y) in (0..1440).flat_map(|x| (0..900).map(move |y| (x, y))) {
            changed += u32::from(apart(&grown, &open, x, y) > 25.);
            // Where the wood without a border is fog all through, the one with a border is too.
            if apart(&open, &fog, x, y) < 1.5 {
                hidden += 1;
                out += u32::from(apart(&grown, &fog, x, y) > 12.);
            }
        }
    }
    println!("{changed} pixels changed, {hidden} of fog, {out} stand out");
    assert!(changed > 20_000 && hidden > 10_000);
    assert!(out < 20, "the wood stands out of the fog at {out} places");
}

/// A wonder everyone is told of, on land the seat does not know: its plot ends in the fog all round, with no rim or sides to
/// be seen, and what is built on it stands whole.
#[test]
fn a_wonder_on_unknown_land_stands_in_the_fog() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let tiles = vec![(); count as usize];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []}).to_string();
    let shore = shores(&land(|_| true).1, 1e9, [0; 4]);
    let spot = 4 * SIZE[0] + 6;
    let [x, y] = middle(spot);
    let mut bare = small_board(&gpu, &packet, shore.clone());
    for (name, stage) in BUILT {
        let mut board = small_board(&gpu, &packet, shore.clone());
        let row = serde_json::json!([0, [[spot, name, stage]]]);
        board.update_landmarks(&row.to_string()).unwrap();
        gpu.packs(&mut board);
        // From straight above, then low from the side.
        for lean in [90., 25.] {
            let view = [x, y, 2.4, lean, 0.];
            let [with, fog] = [&mut board, &mut bare].map(|b| see(&gpu, b, view));
            let apart = |at: [f32; 2]| {
                let [a, b] = [&with, &fog].map(|p| p.get_pixel(at[0] as u32, at[1] as u32).0);
                (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum::<f32>() / 3.
            };
            let built = (450..990)
                .flat_map(|x| (200..700).map(move |y| [x as f32, y as f32]))
                .filter(|&at| apart(at) > 25.)
                .count();
            assert!(
                built > 8000,
                "{name} {stage} from {lean}: {built} pixels of it show"
            );
            // Round the top of the plot just inside its rim, or down its near side.
            let sixth = std::f32::consts::FRAC_PI_3;
            let rim: Vec<_> = if lean == 90. {
                let round = |a: i32| {
                    let turn = (a as f32).to_radians();
                    let r = 30.6 / (turn % sixth).min(sixth - turn % sixth).cos();
                    [r * turn.cos(), r * turn.sin()]
                };
                (0..360).map(round).collect::<Vec<_>>()
            } else {
                let (sin, cos) = f32::to_radians(lean).sin_cos();
                let side = move |x: i32, z: f32| {
                    let near = 36. - 18. * x.abs() as f32 / 31.18;
                    [x as f32, near * sin - (4.3 + z) * cos]
                };
                (-30..=30)
                    .flat_map(|x| [-1., -2.5, -4.].map(|z| side(x, z)))
                    .collect()
            }
            .into_iter()
            .map(|[x, y]: [f32; 2]| apart([720. + x * 4.8, 450. + y * 4.8]))
            .collect();
            let worst = rim.into_iter().fold(0., f32::max);
            assert!(
                worst < 6.,
                "{name} {stage} from {lean}: its plot is {worst} off the fog"
            );
        }
    }
}

/// The water of a finished wonder moves where the seat sees it now, and only there. Nothing else about one does.
#[test]
fn water_moves_at_the_wonders_somebody_built() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let wet = [
        "MaribDam",
        "GreatLibrary",
        "GrandCanal",
        "VenetianArsenal",
        "BletchleyPark",
        "SuezCanal",
        "KennedySpaceCenter",
    ];
    let count = SIZE[0] * SIZE[1];
    let spot = 5 * SIZE[0] + 5;
    let [x, y] = middle(spot);
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    for land in [Some(true), Some(false), None] {
        let tiles = vec![land.map(|live| ("Plains", live, 0)); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        for (name, stage) in BUILT {
            let row = serde_json::json!([0, [[spot, name, stage]]]);
            board.update_landmarks(&row.to_string()).unwrap();
            // No trees, whose leaves would move as well.
            let wanted = board.packs_wanted().into_iter();
            let own: Vec<_> = wanted.filter(|p| p.starts_with("landmark-")).collect();
            gpu.install(&mut board, &own);
            let mut look = |zoom, seconds| {
                board.set_view([x, y], zoom, 50., 0., [180., 120.]).unwrap();
                let picture = gpu.picture_at(&mut board, [360, 240], seconds);
                (picture, board.ambient())
            };
            let what = format!("{name} {stage}, sight {land:?}");
            let moves = land == Some(true) && stage == 0 && wet.contains(&name);
            let (still, asked) = look(1.25, 0.);
            assert_eq!(asked, 0, "{what} on a stopped clock");
            let (then, asked) = look(1.25, 3.);
            assert_eq!(asked, if moves { 8 } else { 0 }, "{what}");
            let differ = still.pixels().zip(then.pixels()).filter(|(a, b)| a != b);
            let changed = differ.count();
            println!("{what}: {changed} pixels move");
            assert!(
                if moves { changed > 60 } else { changed == 0 },
                "{what}: {changed}"
            );
            // Just past where it stops, the paint could still show it. Something else may have the map drawn again.
            let (far, asked) = look(0.28, 3.);
            assert_eq!(asked, 0, "{what} too far off");
            let later = look(0.28, 7.).0;
            let (a, b) = (far.pixels(), later.pixels());
            let apart: Vec<_> = a.zip(b).filter(|(a, b)| a != b).take(4).collect();
            assert!(apart.is_empty(), "{what} moves too far off: {apart:?}");
        }
    }
}

/// A square pole on a hex's middle, as a wonder, with the place a piece stands on it. Returns the files of its pack.
fn pole(wide: f32, high: f32, place: serde_json::Value) -> BTreeMap<String, Vec<u8>> {
    let (mut corners, mut order) = (Vec::new(), Vec::new());
    for [x, y] in [[1., 0.], [0., 1.], [-1., 0.], [0f32, -1.]] {
        let first = corners.len() as u16 / 24;
        for (side, z) in [(-1., 0.), (1., 0.), (1., high), (-1., high)] {
            let r = 0.5 * wide;
            let at = [r * (x - side * y), r * (y + side * x), z];
            corners.extend(at.iter().flat_map(|v| v.to_le_bytes()));
            corners.extend([x, y, 0., 1.].map(|v| (v * 127.) as i8 as u8));
            corners.extend([0; 8]);
        }
        order.extend(
            [0, 1, 2, 0, 2, 3]
                .iter()
                .flat_map(|i| (first + i).to_le_bytes()),
        );
    }
    let level = serde_json::json!({"corners": [0, 16], "indices": [0, 24]});
    let model = serde_json::json!({"radius": wide, "high": high, "levels": [level]});
    let list = serde_json::json!({"format": 1, "paint": {"size": [4, 4]}, "models": {"land": model}, "place": place});
    BTreeMap::from([
        ("mesh.v".into(), corners),
        ("mesh.i".into(), order),
        ("manifest.json".into(), list.to_string().into_bytes()),
    ])
}

/// A wonder's pack that doesn't say where the wonder stands is refused whole, so the board goes on asking for it.
#[test]
fn a_wonder_pack_without_its_place_stays_wanted() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    let (packet, known) = land(|_| true);
    board.update(&gpu.device, &packet).unwrap();
    let tile = known.iter().position(|&k| k).unwrap();
    let sites = serde_json::json!([0, [[tile, "Fab18", 0]]]);
    board.update_landmarks(&sites.to_string()).unwrap();
    let name = "landmark-fab18";
    let wanted = |board: &Board| board.packs_wanted().iter().any(|n| n == name);
    assert!(wanted(&board));
    let files = pole(10., 20., serde_json::Value::Null);
    let put = board.install_pack(&gpu.device, &gpu.queue, name, &files, &|_, _, _| Ok(()));
    assert!(put.is_err());
    assert!(wanted(&board));
}

/// The shadow of something as thin as a spear fades along its length but never breaks up.
#[test]
fn a_thin_shadow_is_one_unbroken_line() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|_| ("Grassland", true, 0))
        .collect();
    let packet =
        serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []}).to_string();
    let foot = 4 * SIZE[0] + 5;
    let [x, y] = middle(foot);
    const HIGH: f32 = 30.;
    let grey = |_: &str, [w, h]: [u32; 2], to: TexelCopyTextureInfo| {
        gpu.send(
            to,
            &image::RgbaImage::from_pixel(w, h, image::Rgba([90, 90, 90, 255])),
        );
        Ok(())
    };
    for (lean, zoom, most) in [
        (90., 1.25, 0.11),
        (50., 1.25, 0.15),
        (25., 1.25, 0.24),
        (50., 5., 0.1),
    ] {
        let [(bare, ..), (with, board, across)] = [0.01, 0.6].map(|wide| {
            let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
            gpu.grounds(&mut board);
            board.update(&gpu.device, &packet).unwrap();
            let far = [255, 0, 90, 0].repeat(450 * 280);
            board
                .update_shores(&gpu.device, &gpu.queue, [450, 280], [0, 0, 450, 280], &far)
                .unwrap();
            board
                .update_landmarks(&serde_json::json!([0, [[foot, "Fab18", 0]]]).to_string())
                .unwrap();
            let files = pole(wide, HIGH, serde_json::json!([[0., 0.], 0.]));
            board
                .install_pack(&gpu.device, &gpu.queue, "landmark-fab18", &files, &grey)
                .unwrap();
            let across = board
                .set_view([x + 20., y - 10.], zoom, lean, 0., [720., 450.])
                .unwrap();
            (gpu.picture(&mut board, [1440, 900]), board, across)
        });
        // How much darker the ground is, along the line from the foot to the tip and to either side of it.
        let dark = |k: i32, m: i32| {
            let (far, off) = (5. + 0.4 * k as f32, 0.2 * m as f32);
            let [x, y] = [x + 0.882 * far + 0.471 * off, y - 0.471 * far + 0.882 * off];
            let p = across.project_point3(glam::vec3(x, y, board.ground(x, y)));
            let [u, v] = [
                (0.5 + 0.5 * p.x) * 1440. - 0.5,
                (0.5 - 0.5 * p.y) * 900. - 0.5,
            ];
            let light = |i: &image::RgbaImage| {
                let [r, g, b, _] = image::imageops::interpolate_bilinear(i, u, v).unwrap().0;
                f32::from(r) + f32::from(g) + f32::from(b)
            };
            light(&bare) - light(&with)
        };
        let (mut whole, mut jumps) = (0., 0.);
        for (k, m) in (0..75).flat_map(|k| (-20..=20).map(move |m| (k, m))) {
            whole += dark(k, m);
            jumps += (dark(k + 1, m) - dark(k, m)).abs();
        }
        assert!(whole > 30_000., "{lean} {zoom}: hardly a shadow, {whole}");
        assert!(
            jumps < most * whole,
            "{lean} {zoom}: broken up, {}",
            jumps / whole
        );
    }
}

const LONE_HILL: i32 = 4 * SIZE[0] + 5;

/// One hill in a dry Desert, all of it in sight.
fn lone_hill(gpu: &Gpu) -> Board {
    lone_hill_on(gpu, "Desert")
}

/// The same with other land all round it.
fn lone_hill_on(gpu: &Gpu, round: &str) -> Board {
    let mut board = lone_hill_bare(gpu, round);
    gpu.packs(&mut board);
    board
}

/// The same without a single model, so that nothing but the ground shows.
fn lone_hill_bare(gpu: &Gpu, round: &str) -> Board {
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| {
            let terrain = if i == LONE_HILL { "Hills" } else { round };
            Some((terrain, true, 0u8))
        })
        .collect();
    let packet = serde_json::json!({
        "format": FORMAT,
        "seat": 0,
        "size": SIZE,
        "tiles": tiles,
        "wonders": [],
    })
    .to_string();
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    bare_board(gpu, &packet, (size, dry))
}

/// A hill is pale on top and dark round its foot, whichever way its slopes face. With the sun behind the viewer, light alone
/// makes it look like a pit.
#[test]
fn a_hill_is_paler_on_top_than_round_its_foot() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = lone_hill(&gpu);
    let [x, y] = middle(LONE_HILL);
    let picture = see(&gpu, &mut board, [x, y, 3., 90., 0.]);
    let across = board.set_view([x, y], 3., 90., 0., [720., 450.]).unwrap();
    let light = |[near, far]: [f32; 2]| {
        let places = (0..360).map(|k| (k as f32, near + (far - near) * (k % 7) as f32 / 6.));
        let light = places.map(|(turn, r)| {
            let (s, c) = turn.to_radians().sin_cos();
            let at = glam::vec3(x + r * c, y + r * s, board.ground(x + r * c, y + r * s));
            let p = across.project_point3(at);
            let [u, v] = [(0.5 + 0.5 * p.x) * 1440., (0.5 - 0.5 * p.y) * 900.];
            let p = picture.get_pixel(u as u32, v as u32).0;
            p[..3].iter().map(|&v| f32::from(v)).sum::<f32>() / 3.
        });
        light.sum::<f32>() / 360.
    };
    let [top, foot] = [light([0., 9.]), light([22., 29.])];
    println!("{top} on top, {foot} round the foot");
    // With paint that follows only the light it is about 17.
    assert!(top > foot + 24.);
}

/// People read a shape as lit from above. The sun stands still over the board, so from some sides it shines from below on the
/// screen, and a hill whose far side is much darker than its near side looks like a pit.
#[test]
fn a_lone_hill_reads_as_a_hill_from_every_side() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(LONE_HILL);
    let mut worst = f32::MAX;
    for (round, turn) in ["Desert", "Grassland"]
        .into_iter()
        .flat_map(|round| (0..8).map(move |k| (round, 45. * k as f32)))
    {
        let mut board = lone_hill_on(&gpu, round);
        let picture = see(&gpu, &mut board, [x, y, 1.25, 50., turn]);
        let across = board
            .set_view([x, y], 1.25, 50., turn, [720., 450.])
            .unwrap();
        let on_screen = |dx: f32, dy: f32| {
            let at = glam::vec3(x + dx, y + dy, board.ground(x + dx, y + dy));
            let p = across.project_point3(at);
            [(0.5 + 0.5 * p.x) * 1440., (0.5 - 0.5 * p.y) * 900.]
        };
        // The way on the board that runs straight up the screen.
        let away = (0..360)
            .map(|k| (k as f32).to_radians())
            .min_by(|a, b| {
                let height = |t: f32| on_screen(300. * t.cos(), 300. * t.sin())[1];
                height(*a).total_cmp(&height(*b))
            })
            .unwrap();
        let light = |middle: f32| {
            let places = (-60..=60).flat_map(|k| (8..=20).map(move |r| (k as f32, r as f32)));
            let light = places.map(|(k, r)| {
                let (s, c) = (middle + k.to_radians()).sin_cos();
                let [u, v] = on_screen(r * c, r * s);
                let p = picture.get_pixel(u as u32, v as u32).0;
                p[..3].iter().map(|&v| f32::from(v)).sum::<f32>() / 3.
            });
            light.sum::<f32>() / (121. * 13.)
        };
        let [far, near] = [light(away), light(away + std::f32::consts::PI)];
        println!(
            "{round}, turned {turn}: far side {far:.1}, near side {near:.1}, {:.1}",
            far - near
        );
        // Unturned, the light comes from the side, and hills keep it as it is.
        if turn > 0. {
            worst = worst.min(far - near);
        }
    }
    println!("worst {worst:.1}");
    // With a light that takes no notice of the view it is about -82.
    assert!(worst > -25., "{worst}");
}

/// A Desert hill keeps the sand's warm hue across its slopes—no green hill tint—while shading its lee side cleanly
/// against flat sand.
#[test]
fn desert_hill_keeps_sand_colour_without_green_tint() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let hill = LONE_HILL;
    let flat = 4 * SIZE[0] + 3;
    // The ground's own colour: the shrubs that grow on it are green.
    let mut board = lone_hill_bare(&gpu, "Desert");
    let [hx, hy] = middle(hill);
    let [fx, fy] = middle(flat);
    let across = board
        .set_view([(hx + fx) * 0.5, hy], 1.6, 50., 0., [720., 450.])
        .unwrap();
    let picture = gpu.picture(&mut board, [1440, 900]);

    let sample_hex = |cx: f32, cy: f32| {
        let mut pixels = Vec::new();
        for iy in -10..=10 {
            for ix in -10..=10 {
                let (dx, dy) = (ix as f32 * 2.0, iy as f32 * 2.0);
                if dx.hypot(dy) > 20. {
                    continue;
                }
                let (x, y) = (cx + dx, cy + dy);
                let p = across.project_point3(glam::vec3(x, y, board.ground(x, y)));
                let u = ((0.5 + 0.5 * p.x) * 1440. - 0.5).round() as u32;
                let v = ((0.5 - 0.5 * p.y) * 900. - 0.5).round() as u32;
                pixels.push(picture.get_pixel(u, v).0);
            }
        }
        pixels
    };

    let hill_px = sample_hex(hx, hy);
    let flat_px = sample_hex(fx, fy);
    let mean_rg = |ps: &[[u8; 4]]| {
        ps.iter()
            .map(|p| f32::from(p[0]) - f32::from(p[1]))
            .sum::<f32>()
            / ps.len() as f32
    };
    let mean_gb = |ps: &[[u8; 4]]| {
        ps.iter()
            .map(|p| f32::from(p[1]) - f32::from(p[2]))
            .sum::<f32>()
            / ps.len() as f32
    };
    let luma_range = |ps: &[[u8; 4]]| {
        let mut ls: Vec<f32> = ps
            .iter()
            .map(|p| 0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2]))
            .collect();
        ls.sort_by(f32::total_cmp);
        ls[ls.len() * 9 / 10] - ls[ls.len() / 10]
    };

    let (flat_rg, hill_rg) = (mean_rg(&flat_px), mean_rg(&hill_px));
    let (flat_gb, hill_gb) = (mean_gb(&flat_px), mean_gb(&hill_px));
    let min_hill_rg = hill_px
        .iter()
        .map(|p| i32::from(p[0]) - i32::from(p[1]))
        .min()
        .unwrap();
    let (flat_spread, hill_spread) = (luma_range(&flat_px), luma_range(&hill_px));

    // Warm desert sand stays strictly warmer than green/grey across the whole hill (no green tint).
    assert!(
        hill_rg >= flat_rg - 2.0,
        "desert hill shifted away from sand warmth: hill R-G {hill_rg:.2} vs flat {flat_rg:.2}"
    );
    assert!(
        min_hill_rg >= 8,
        "desert hill has cool/grey/green pixel(s): min R-G {min_hill_rg} (flat mean {flat_rg:.2})"
    );
    assert!(
        hill_gb >= flat_gb - 6.0,
        "desert hill lost sand yellow-ochre chroma: hill G-B {hill_gb:.2} vs flat {flat_gb:.2}"
    );
    // Hill must still read with clear sunlit-brow vs shaded-lee contrast compared to flat sand.
    assert!(
        hill_spread > flat_spread + 18.0,
        "desert hill shading too faint: hill spread {hill_spread:.1} vs flat {flat_spread:.1}"
    );
}

/// Sea in sight, but for one hex that is remembered and one that is not explored. Land lies west of `shore`.
fn sea(gpu: &Gpu, [remembered, hidden]: [i32; 2], shore: f32) -> Board {
    let tile = |i| (i != hidden).then_some(("Coast", i != remembered, 0));
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1]).map(tile).collect();
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    small_board(gpu, &land.to_string(), coast(shore))
}

/// The shore of a map with land west of `shore` and water east of it.
fn coast(shore: f32) -> ([u32; 2], Vec<u8>) {
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let texels = (0..size[0] * size[1]).flat_map(|k| {
        let x = 2. * (k % size[0]) as f32 + 1. - 62.353_83 / 2.;
        // A river's far edge along it, or the board would bend this straight coast.
        let kept = if (shore - x).abs() < 60. { 40 } else { 0 };
        [
            (128. + 8. * (shore - x)).clamp(8., 248.) as u8,
            0,
            160,
            kept,
        ]
    });
    (size, texels.collect())
}

/// Land with water east of one of its hexes, and these units with every pack but `without`. Seen from over the water's edge.
fn shore(gpu: &Gpu, units: serde_json::Value, without: &str) -> Board {
    let [x, y] = middle(ASHORE);
    let edge = x + 62.353_83 / 2.;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| {
            let wet = middle(t)[0] > edge;
            (if wet { "Coast" } else { "Plains" }, true, 0)
        })
        .collect();
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let mut board = small_board(gpu, &land.to_string(), coast(edge));
    board
        .update_units(&serde_json::json!([0, units]).to_string())
        .unwrap();
    let mut wanted = board.packs_wanted();
    wanted.retain(|name| name != without);
    gpu.install_with(&mut board, &wanted, &|_| {});
    board
        .set_view([edge, y - 10.], 2.4, 50., 0., [180., 120.])
        .unwrap();
    board
}
const ASHORE: i32 = 5 * SIZE[0] + 5;
type Row = [f32; legatum_render::board::POSE];
/// Unit `n` on its way east, `past` the water's edge, `gone` of it no longer shows. Its gear stands `aside`.
fn crossing(n: usize, home: i32, [past, down]: [f32; 2], gone: f32, aside: [f32; 2]) -> Row {
    let [x, y] = middle(ASHORE);
    let [x, y] = [x + 62.353_83 / 2. + past, y + down];
    let gear = [x + aside[0], y + aside[1]];
    let turned = -std::f32::consts::FRAC_PI_2;
    let [n, home] = [n as f32, home as f32];
    [
        n, home, x, y, turned, 1., -1., 0.5, 1., 0., gone, gear[0], gear[1], x, y, 0., 0.,
    ]
}
fn man(gone: f32) -> Row {
    crossing(0, ASHORE, [6., 0.], gone, [0.; 2])
}
fn boat(gone: f32) -> Row {
    crossing(0, ASHORE + 1, [17.5, 0.], gone, [0.; 2])
}

/// Going aboard, a unit has a row for itself and one for its boat (`Pose::read`). Each fades by its own amount, and once one
/// is gone nothing of it is left.
#[test]
fn a_unit_going_aboard_shows_with_its_boat() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let units = serde_json::json!([{"id": 7, "kind": "Spearman", "color": [40, 90, 160, 255]}]);
    let mut board = shore(&gpu, units, "");
    let mut shot = |rows: &[Row]| {
        // The page counts it once.
        let had = board.pose_units(rows.as_flattened());
        assert_eq!(had, if rows.is_empty() { vec![] } else { vec![7] });
        gpu.picture_at(&mut board, [360, 240], 0.)
    };
    let differ = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
    };
    let bare = shot(&[]);
    let [him, it] = [man(0.), boat(0.)].map(|r| shot(&[r]));
    let both = shot(&[man(0.), boat(0.)]);
    let halfway = shot(&[man(0.5), boat(0.)]);
    for (name, a, b) in [
        ("him", &him, &bare),
        ("the boat", &it, &bare),
        ("the boat beside him", &both, &him),
        ("him beside the boat", &both, &it),
        ("him as he goes", &halfway, &it),
        ("what has gone of him", &halfway, &both),
    ] {
        assert!(differ(a, b) > 400, "{name}: {}", differ(a, b));
    }
    assert_eq!(differ(&shot(&[man(1.), boat(0.)]), &it), 0, "he is gone");
    assert_eq!(differ(&shot(&[man(0.), boat(1.)]), &him), 0, "no boat yet");
}

/// The page paints a flat picture of whoever has no solid piece. It may not do so over a boat that is drawn.
#[test]
fn a_boat_stands_for_whoever_has_no_figure_yet() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let units = serde_json::json!([{"id": 7, "kind": "Spearman", "color": [40, 90, 160, 255]}]);
    let mut board = shore(&gpu, units, "unit-foot");
    assert!(
        board.pose_units(&man(0.)).is_empty(),
        "his pack is still to come"
    );
    assert_eq!(
        board.pose_units([man(0.5), boat(0.)].as_flattened()),
        [7],
        "the boat"
    );
}

/// A missing pack leaves the page free to show its painted fallback.
#[test]
fn a_boat_is_requested_only_for_the_units_present_and_can_arrive_late() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    for (kind, craft) in [
        ("Musketman", "unit-hoy"),
        ("EarlyTank", "unit-landing-craft"),
    ] {
        let units = serde_json::json!([{"id": 7, "kind": kind, "color": [40, 90, 160, 255]}]);
        let mut board = shore(&gpu, units, craft);
        let wanted = board.packs_wanted();
        for name in ["unit-ship", "unit-hoy", "unit-landing-craft"] {
            assert_eq!(wanted.iter().any(|n| n == name), name == craft);
        }
        assert!(board.pose_units(&boat(0.)).is_empty());
        assert_eq!(board.pose_units([man(0.), boat(0.5)].as_flattened()), [7]);
        gpu.install(&mut board, &[craft.into()]);
        assert_eq!(board.pose_units(&boat(0.)), [7]);
    }
}

/// How much brighter each place of `b` is than the same place of `a`, for each colour.
fn change(a: &image::RgbaImage, b: &image::RgbaImage) -> Vec<f32> {
    (a.pixels().zip(b.pixels()))
        .flat_map(|(a, b)| [0, 1, 2].map(|i| f32::from(b.0[i]) - f32::from(a.0[i])))
        .collect()
}

/// A boat that comes or goes brings its shade and its shadow with it. Neither may stand there before the boat does, dark and grey
/// on the water, nor go out at once when half of it is gone.
#[test]
fn a_boat_fades_with_its_shade_and_its_shadow() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let units = serde_json::json!([{"id": 7, "kind": "Spearman", "color": [40, 90, 160, 255]}]);
    let mut board = shore(&gpu, units, "");
    let mut shot = |gone: f32| {
        board.pose_units(&boat(gone));
        gpu.picture_at(&mut board, [360, 240], 0.)
    };
    let [bare, whole] = [1., 0.].map(&mut shot);
    let full = change(&bare, &whole);
    let mut wrong = vec![];
    // Places that end up darker than the water and the boat both.
    for gone in [0.95, 0.9, 0.8, 0.7] {
        let now = change(&bare, &shot(gone));
        let dark = (now.iter().zip(&full))
            .filter(|(now, full)| **now < full.min(0.) - 12.)
            .count();
        let most = 0.35f32.max(1.5 * (1. - gone));
        let early = (now.iter().zip(&full))
            .filter(|(now, full)| **full < -40. && **now < **full * most - 8.)
            .count();
        eprintln!("drew {gone} gone: {dark} places too dark, {early} too early");
        // A faint edge is left for the last frame. The print of a whole boat is ten times that.
        if dark > 900 || early > 4000 {
            wrong.push(gone);
        }
    }
    let [before, after] = [0.49, 0.51].map(&mut shot);
    let step = change(&before, &after);
    let jumps = step.iter().filter(|v| v.abs() > 20.).count();
    eprintln!("drew the middle: {jumps} places jump");
    assert!(jumps < 400 && wrong.is_empty(), "{jumps}, {wrong:?}");
}

/// Siege gear has no bones, and fades beside whoever goes aboard, alone or among others who do.
#[test]
fn siege_gear_fades_with_whoever_goes_aboard() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut wrong = vec![];
    for gear in ["ladders", "siege-tower", "catapult", "trebuchet", "bombard"] {
        let color = [40, 90, 160, 255];
        let units = serde_json::json!([{"id": 7, "kind": "Spearman", "color": color, "gear": gear},
            {"id": 8, "kind": "Horseman", "color": color}]);
        let mut board = shore(&gpu, units, "");
        let him = |gone| crossing(0, ASHORE, [14., 0.], gone, [-28., 10.]);
        let rider = |gone| crossing(1, ASHORE, [22., -46.], gone, [0.; 2]);
        let shot = |board: &mut Board, rows: &[Row]| {
            board.pose_units(rows.as_flattened());
            gpu.picture_at(board, [360, 240], 0.)
        };
        // Only where the gear is: left of whoever it belongs to.
        let left = |a: &image::RgbaImage, b: &image::RgbaImage| -> Vec<f32> {
            (change(a, b).into_iter().enumerate())
                .filter(|(k, _)| k / 3 % 360 < 170)
                .map(|(_, v)| v)
                .collect()
        };
        let shaded = [1., 0.95].map(|gone| shot(&mut board, &[him(gone)]));
        board.without_contact_shade();
        let [bare, last, late, half, whole] =
            [1., 0.95, 0.8, 0.5, 0.].map(|gone| shot(&mut board, &[him(gone)]));
        // The contact shade that the last of it leaves. The grass that made way for it is not back yet, so its own shade is missing: only darker counts.
        let [none, some] = [(&bare, &shaded[0]), (&last, &shaded[1])].map(|(a, b)| left(a, b));
        let print = (none.iter().zip(&some))
            .filter(|(a, b)| **b - **a < -25.)
            .count();
        let [late, half, whole] = [&late, &half, &whole].map(|b| left(&bare, b));
        // Its shadow goes sooner than it does, so only what still shows late counts.
        let pairs = || {
            (whole.iter().zip(&half).zip(&late))
                .filter(|((w, _), l)| w.abs() > 40. && l.abs() > 5.)
                .map(|((w, h), _)| h / w)
        };
        let seen = pairs().count();
        let share = pairs().sum::<f32>() / seen.max(1) as f32;
        // Beside another who fades too, whose bones it must not take for its own.
        let [alone, beside] =
            [vec![rider(0.5)], vec![him(0.5), rider(0.5)]].map(|rows| shot(&mut board, &rows));
        let beside = left(&alone, &beside);
        let off = (beside.iter().zip(&half))
            .filter(|(a, b)| (**a - **b).abs() > 6.)
            .count();
        eprintln!(
            "drew {gear}: {seen} values, half gone shows {share}, {print} left at the last, {off} differ beside another"
        );
        if seen < 500 || !(0.35..0.65).contains(&share) || print > 400 || off > 60 {
            wrong.push(gear);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn caravans_go_only_where_the_seat_sees_the_road() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // A road east through the middle of plain land, in sight or only remembered.
    let from = 4 * SIZE[0] + 3;
    let path: Vec<i32> = (from..from + 6).collect();
    let mut roads = vec![0u8; (SIZE[0] * SIZE[1]) as usize];
    for &t in &path {
        roads[t as usize] = u8::from(t < from + 5) | u8::from(t > from) << 3;
    }
    let open = |live: bool| {
        let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
            .map(|t| ("Plains", live || !path.contains(&t), 0))
            .collect();
        let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles});
        let size = [
            ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
            (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
        ];
        let texels = [248, 0, 160, 0].repeat((size[0] * size[1]) as usize);
        let mut board = bare_board(&gpu, &land.to_string(), (size, texels));
        board.update_roads(&roads).unwrap();
        let [x, y] = middle(from + 2);
        board
            .set_view([x + 30., y], 1.25, 50., 0., [720., 450.])
            .unwrap();
        board
    };
    let send = |board: &mut Board, load: i32, era: u8| {
        let row = serde_json::json!([0, [{"path": path, "load": load, "era": era}], []]);
        board.update_caravans(&row.to_string()).unwrap();
        gpu.packs(board);
    };
    let shot = |board: &mut Board, seconds| gpu.picture_at(board, [720, 450], seconds);
    let mut board = open(true);
    let empty = shot(&mut board, 1.);
    assert_eq!(board.ambient(), 0);
    // The same land with its trees, which sway.
    let mut quiet = board;
    gpu.packs(&mut quiet);
    let mut looks: Vec<image::RgbaImage> = vec![];
    for era in [0, 4, 6, 8] {
        let mut board = open(true);
        assert!(!board.packs_wanted().contains(&"caravans".to_string()));
        let row = serde_json::json!([0, [{"path": path, "load": 40, "era": era}], []]);
        board.update_caravans(&row.to_string()).unwrap();
        gpu.install(&mut board, &["caravans".to_string()]);
        assert!(
            shot(&mut board, 1.) == empty,
            "no gateways yet, so nobody shows"
        );
        assert_eq!(board.ambient(), 0);
        shot(&mut board, 0.);
        send(&mut board, 40, era);
        let still = shot(&mut board, 0.);
        assert_eq!(board.ambient(), 0, "a stopped clock asks for no frames");
        assert!(shot(&mut board, 0.) == still);
        let there = shot(&mut board, 0.4);
        assert_eq!(board.ambient(), 12);
        let differ = |a: &image::RgbaImage, b: &image::RgbaImage| {
            a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
        };
        assert!(differ(&there, &empty) > 400, "{}", differ(&there, &empty));
        assert!(differ(&there, &still) > 50, "nobody moves");
        assert!(looks.iter().all(|l| differ(l, &still) > 200), "era {era}");
        looks.push(still);
        // Once the town is under attack all drive home, and the board asks for no more frames until the road is opened.
        board.look_away();
        let row = serde_json::json!([0, [{"path": path, "load": 10, "era": era}], []]);
        board.update_caravans(&row.to_string()).unwrap();
        shot(&mut board, 0.);
        let mut now = 0.;
        gpu.picture_at(&mut board, [72, 45], 0.1);
        let shut = serde_json::json!([0, [{"path": path, "load": 10, "era": era}], [from + 5]]);
        board.update_caravans(&shut.to_string()).unwrap();
        while board.ambient() > 0 || now == 0. {
            assert!(now < 150., "they never arrive, {era}");
            now += 1. / f32::from(board.ambient().max(12));
            gpu.picture_at(&mut board, [72, 45], now + 0.1);
        }
        assert!(now > 20., "they drive, {era}");
        let gone = shot(&mut board, now + 0.1);
        assert!(
            differ(&gone, &shot(&mut quiet, now + 0.1)) < 50,
            "all are home, {era}"
        );
        board.update_caravans(&row.to_string()).unwrap();
        shot(&mut board, now + 0.2);
        assert!(board.ambient() > 0, "the next set off, {era}");
        // An earlier turn has nobody of this one.
        board.look_away();
        board.update_caravans("[0, [], []]").unwrap();
        assert!(
            differ(&shot(&mut board, 0.), &shot(&mut quiet, 0.)) < 50,
            "gone at once, {era}"
        );
    }
    // A town's pennants beside the road ask for fewer frames, and take none from the caravans.
    let mut board = open(true);
    let town = serde_json::json!([
        0,
        [[from + SIZE[0] + 2, 7, 1, 1, "Rome", 0, 0, 0, [200, 40, 40]]]
    ]);
    board.update_cities(&town.to_string()).unwrap();
    gpu.packs(&mut board);
    shot(&mut board, 0.4);
    assert_eq!(board.ambient(), 8, "the pennants alone");
    send(&mut board, 40, 4);
    shot(&mut board, 0.4);
    assert_eq!(board.ambient(), 12, "the pennants slow the caravans");
    // With nothing else on the map that moves, the board itself asks for the frames that bring the next one, also when
    // goods come back to a road that had none.
    let mut board = open(true);
    let mut now = 0.;
    for again in [false, true] {
        board.update_caravans("[0, [], []]").unwrap();
        shot(&mut board, now + 0.1);
        // Whoever is still on the road arrives first, and then the board asks for no more frames.
        assert_eq!(board.ambient() > 0, again);
        let until = now + 70.;
        while board.ambient() > 0 {
            assert!(now < until, "the last one never arrives");
            now += 1. / f32::from(board.ambient());
            gpu.picture_at(&mut board, [72, 45], now + 0.1);
        }
        // So short a road is empty for a while between two.
        let row = serde_json::json!([0, [{"path": path[..2], "load": 1, "era": 8}], []]);
        board.update_caravans(&row.to_string()).unwrap();
        let gates = "caravan-gates".to_string();
        // Once here, they stay.
        assert_eq!(board.packs_wanted().contains(&gates), !again);
        if !again {
            gpu.install(&mut board, &["caravans".to_string(), gates]);
        }
        let (mut waited, mut came) = (false, false);
        let until = now + 70.;
        while now < until && !(waited && came) {
            gpu.picture_at(&mut board, [72, 45], now + 0.2);
            assert!(board.ambient() > 0, "nobody will ever set off");
            waited |= board.ambient() == 3;
            came |= waited && board.ambient() == 12;
            now += 1. / f32::from(board.ambient());
        }
        assert!(waited && came, "{waited} {came}");
    }
    // On a road it only remembers, the seat sees nobody, and the board asks for no more frames.
    // The same moments without goods, since the fog itself may move.
    let fog = |load: Option<i32>| {
        let mut board = open(false);
        gpu.packs(&mut board);
        shot(&mut board, 1.);
        if let Some(load) = load {
            send(&mut board, load, 0);
        }
        let seen = shot(&mut board, 1.4);
        (seen, board.ambient())
    };
    let (bare, goods) = (fog(None), fog(Some(40)));
    let differ = (bare.0.pixels().zip(goods.0.pixels()))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(differ, 0, "caravans in the fog");
    assert_eq!(goods.1, bare.1, "frames for caravans nobody sees");
}

/// A new bridge moves a gateway, and the houses under it, in the frame that first shows the bridge.
#[test]
fn a_gateway_gives_way_to_a_bridge_at_once() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let from = 4 * SIZE[0] + 3;
    let path: Vec<i32> = (from..from + 4).collect();
    let land = |river: bool| {
        let edges = |t: i32| u8::from(river && t == from) | u8::from(river && t == from + 1) << 3;
        let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
            .map(|t| ("Plains", true, edges(t)))
            .collect();
        serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles}).to_string()
    };
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let [x, y] = middle(from);
    let bank = x + 31.176_915;
    let texel = |i: u32| {
        let inside = 1.8 - (2. * (i % size[0]) as f32 + 1. - 31.176_915 - bank).abs();
        [248, (128. + 16. * inside).clamp(0., 255.) as u8, 90, 58]
    };
    let texels: Vec<u8> = (0..size[0] * size[1]).flat_map(texel).collect();
    let mut board = bare_board(&gpu, &land(false), (size, texels));
    let mut roads = vec![0u8; (SIZE[0] * SIZE[1]) as usize];
    for &t in &path {
        roads[t as usize] = u8::from(t < from + 3) | u8::from(t > from) << 3;
    }
    board.update_roads(&roads).unwrap();
    let towns = [from, from + 3].map(|t| serde_json::json!([t, 7, 1, 1, "Rome", 0, 0, 0]));
    board
        .update_cities(&serde_json::json!([0, towns]).to_string())
        .unwrap();
    let row = serde_json::json!([0, [{"path": path, "load": 1, "era": 3}], []]);
    board.update_caravans(&row.to_string()).unwrap();
    gpu.packs(&mut board);
    board
        .set_view([x + 20., y], 4., 50., 0., [720., 450.])
        .unwrap();
    let shot = |board: &mut Board| gpu.picture_at(board, [720, 450], 0.);
    let before = shot(&mut board);
    assert!(shot(&mut board) == before);
    board.update(&gpu.device, &land(true)).unwrap();
    let bridge = shot(&mut board);
    assert!(bridge != before, "no bridge");
    assert!(shot(&mut board) == bridge, "the gateway came a frame late");
}

#[test]
fn fish_swim_only_where_the_seat_sees_them() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let size = [720, 450];
    let tile = 3 * SIZE[0] + 5;
    let (remembered, hidden) = (tile + 1, tile + 2);
    let mut board = sea(&gpu, [remembered, hidden], -99.);
    let [x, y] = middle(tile);
    let look = |board: &mut Board, aim: [f32; 2], zoom| {
        board.set_view(aim, zoom, 50., 0., [720., 450.]).unwrap();
    };
    look(&mut board, [x, y], 1.25);
    let shot = |board: &mut Board, seconds| gpu.picture_at(board, size, seconds);
    let tell = |board: &mut Board, tiles: &[i32]| {
        board.update_fish(&serde_json::json!([0, tiles]).to_string())
    };
    let (still, later) = (shot(&mut board, 0.), shot(&mut board, 5.));
    assert!(
        board.ambient() == 0,
        "open sea asks for the slow tick itself"
    );
    // The page sends neither, and the board would show neither.
    tell(&mut board, &[remembered]).unwrap();
    assert!(shot(&mut board, 5.) == later, "fish on remembered water");
    assert!(board.ambient() == 0);
    assert!(tell(&mut board, &[hidden]).is_err());
    assert!(board.update_fish("[1,[0]]").is_err(), "another seat's fish");
    tell(&mut board, &[tile]).unwrap();
    let there = shot(&mut board, 5.);
    let changed: Vec<_> = (there.enumerate_pixels().zip(later.pixels()))
        .filter(|((_, _, a), b)| a != b)
        .map(|((x, y, _), _)| [x as f32, y as f32])
        .collect();
    assert!(changed.len() > 100, "only {} pixels of fish", changed.len());
    let picked = changed.iter().filter_map(|&at| board.pick(at));
    assert!(
        picked.clone().all(|(_, t)| t == tile as u32),
        "fish leave their hex"
    );
    assert!(board.ambient() == 8);
    assert!(shot(&mut board, 5.125) != there, "the fish are still");
    // On a stopped clock they are there, and hold still.
    let stopped = shot(&mut board, 0.);
    assert!(stopped != still && shot(&mut board, 0.) == stopped);
    assert!(board.ambient() == 0);
    // Out of view, or too small to be seen, they ask for nothing.
    look(&mut board, [x + 3000., y], 1.25);
    shot(&mut board, 6.);
    assert!(board.ambient() == 0, "fish out of view");
    look(&mut board, [x, y], 0.3);
    shot(&mut board, 6.);
    assert!(board.ambient() == 0, "fish too small to see");
    // Another seat starts without them.
    let land = serde_json::json!({"format": FORMAT, "seat": 1, "size": SIZE, "tiles": vec![("Coast", true, 0); (SIZE[0] * SIZE[1]) as usize]});
    board.update(&gpu.device, &land.to_string()).unwrap();
    look(&mut board, [x, y], 1.25);
    shot(&mut board, 6.);
    assert!(board.ambient() == 0, "the last seat's fish");
}

/// In the open, the town burns. Where the same flames would cross the Spearman, the solid figure hides them.
#[test]
fn roof_fires_stay_behind_the_garrison() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = (SIZE[0] * SIZE[1]) as usize;
    let tiles = vec![("Desert", true, 0); count];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let known: Vec<_> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let mut board = bare_board(&gpu, &packet.to_string(), (size, inland));
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let hurt = |board: &mut Board, burnt: u8| {
        let city = serde_json::json!([0, [[tile, 7, 0, 1, "India", 0, 0, burnt, [150, 40, 80]]]]);
        board.update_cities(&city.to_string()).unwrap();
    };
    hurt(&mut board, 0);
    board
        .update_units(r#"[0,[{"id":1,"kind":"Spearman","color":[150,40,80,255]}]]"#)
        .unwrap();
    let packs: Vec<_> = board
        .packs_wanted()
        .into_iter()
        .filter(|p| p.starts_with("town-") || p == "unit-foot")
        .collect();
    gpu.install(&mut board, &packs);
    board
        .set_view([x, y - 6.], 2.4, 50., 0., [180., 120.])
        .unwrap();
    let pictures = |board: &mut Board| {
        [0, 1, 3].map(|burnt| {
            hurt(board, burnt);
            gpu.picture_at(board, [360, 240], 0.)
        })
    };
    let [clear, smoke, fire] = pictures(&mut board);
    let flame = |p: &image::Rgba<u8>| p[0] > 215 && p[0] > p[2].saturating_add(100);
    let hot: Vec<_> = fire
        .enumerate_pixels()
        .filter(|&(x, y, p)| flame(p) && !flame(smoke.get_pixel(x, y)))
        .collect();
    assert!(hot.len() > 35, "only {} flame pixels", hot.len());
    // Step left from the normal garrison position, in front of the western roof, wherever this town has it: 4.8 of these pixels to a unit.
    let west: Vec<_> = hot
        .iter()
        .map(|p| p.0 as f32)
        .filter(|x| *x < 180.)
        .collect();
    assert!(west.len() > 12, "only {} on the western roof", west.len());
    let step = (west.iter().sum::<f32>() / west.len() as f32 - 180.) / 4.8;
    let row: [f32; legatum_render::board::POSE] = [
        0.,
        tile as f32,
        x + step,
        y,
        0.,
        0.,
        0.,
        0.,
        1.,
        0.,
        0.,
        x,
        y,
        x,
        y,
        0.,
        0.,
    ];
    assert_eq!(board.pose_units(&row), [1]);
    let [guard, _, burning] = pictures(&mut board);
    let hidden = hot
        .iter()
        .filter(|&&(x, y, _)| {
            let figure = guard.get_pixel(x, y);
            figure != clear.get_pixel(x, y) && figure == burning.get_pixel(x, y)
        })
        .count();
    assert!(
        hidden > 12,
        "only {hidden} flame pixels hidden by the garrison"
    );
}

/// Pennants fly over a town in its owner's colour. They stream only over a town in sight, and only while the clock runs.
#[test]
fn a_pennant_streams_only_over_a_town_in_sight() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = SIZE[0] * SIZE[1];
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let differ = |a: &image::RgbaImage, b: &image::RgbaImage| {
        a.pixels().zip(b.pixels()).filter(|(a, b)| a != b).count()
    };
    let [red, blue] = [[200, 40, 40], [40, 80, 200]];
    for live in [true, false] {
        let tiles = vec![("Desert", live, 0); count as usize];
        let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
        let mut board = bare_board(&gpu, &packet.to_string(), (size, inland.clone()));
        let own = |board: &mut Board, color: [u8; 3]| {
            let town = serde_json::json!([0, [[tile, 7, 2, 1, "Rome", 1, 0, 0, color]]]);
            board.update_cities(&town.to_string()).unwrap();
        };
        own(&mut board, red);
        // Its houses alone: no scrub, which sways too.
        let own_houses = board
            .packs_wanted()
            .into_iter()
            .filter(|p| p.starts_with("town-"));
        gpu.install(&mut board, &own_houses.collect::<Vec<_>>());
        assert_eq!(board.towns(), [tile as u32]);
        let look = |board: &mut Board, [x, y, zoom]: [f32; 3], seconds| {
            board.set_view([x, y], zoom, 50., 0., [180., 120.]).unwrap();
            let picture = gpu.picture_at(board, [360, 240], seconds);
            (picture, board.ambient())
        };
        let near = [x, y, 2.4];
        let (still, asked) = look(&mut board, near, 0.);
        assert_eq!(asked, 0, "a stopped clock");
        for seconds in [3., 6.] {
            let (then, asked) = look(&mut board, near, seconds);
            let changed = differ(&still, &then);
            assert_eq!(asked, if live { 8 } else { 0 });
            assert!(if live { changed > 40 } else { changed == 0 }, "{changed}");
        }
        assert!(look(&mut board, near, 0.).0 == still, "as it was");
        for far in [[x, y, 0.3], [x + 9000., y, 2.4]] {
            assert_eq!(look(&mut board, far, 6.).1, 0, "nothing to see at {far:?}");
        }
        // Another empire's town differs in its pennants alone, and the board has to be told of nothing else.
        own(&mut board, blue);
        let taken = look(&mut board, near, 0.).0;
        let changed = differ(&still, &taken);
        assert!(
            (40..2500).contains(&changed),
            "{changed} pixels changed hands"
        );
        // The town falls to ruins.
        board.update_cities("[0,[]]").unwrap();
        assert_eq!(look(&mut board, near, 6.).1, 0, "a pennant over no town");
    }
}

#[test]
fn fish_beside_a_coast_keep_to_the_water_of_their_hex_on_a_plain_screen() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let size = [720, 450];
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    // Land takes the west of the hex. The next one east is remembered.
    let shore = x - 14.;
    let mut board = sea(&gpu, [tile + 1, -1], shore);
    let fish = |board: &mut Board, tiles: &[i32]| {
        let tiles = serde_json::json!([0, tiles]).to_string();
        board.update_fish(&tiles).unwrap();
    };
    // The normal view, straight down, low and turned, then the opening zoom with the fish far up the screen.
    for [zoom, lean, turn, south] in [
        [1.25, 50., 0., 0.],
        [1.25, 90., 0., 0.],
        [1.25, 20., 130., 0.],
        [0.9, 50., 0., 230.],
    ] {
        let view = [720., 450.];
        board.set_view([x, y + south], zoom, lean, turn, view);
        for seconds in [3., 11., 19., 27., 35.] {
            fish(&mut board, &[]);
            let without = gpu.picture_at(&mut board, size, seconds);
            fish(&mut board, &[tile, tile + 1]);
            let with = gpu.picture_at(&mut board, size, seconds);
            assert_eq!(board.ambient(), 8, "{zoom} {lean}");
            let mut changed = 0;
            for (px, py, _) in with
                .enumerate_pixels()
                .filter(|&(x, y, p)| p != without.get_pixel(x, y))
            {
                changed += 1;
                // Along the crest of a bank that hides the water behind it, one pixel shows some of both: the next one is water.
                let water = |[i, j]: [f32; 2]| {
                    let spot = board.pick([px as f32 + 0.5 + i, py as f32 + 0.5 + j]);
                    spot.is_some_and(|(at, on)| on == tile as u32 && at[0] > shore)
                };
                let beside = [[0., 0.], [1., 0.], [-1., 0.], [0., 1.], [0., -1.]];
                assert!(beside.into_iter().any(water), "{px}, {py} at {seconds} s");
            }
            assert!(changed > 40, "{changed} pixels at {zoom}x, lean {lean}");
        }
    }
}

/// The same beside a coast as the page tells it, along the sides of the hexes, which the board bends.
#[test]
fn fish_keep_to_the_water_where_the_board_bends_the_coast() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let is_land = |t: i32| t % SIZE[0] < 5;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|t| (if is_land(t) { "Grassland" } else { "Coast" }, true, 0))
        .collect();
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let size = shore_size();
    let texels = (0..size[0] * size[1]).flat_map(|at| {
        let x = 2. * (at % size[0]) as f32 + 1. - 62.353_83 / 2.;
        let y = 2. * (at / size[0]) as f32 + 1. - 36.;
        let near = |land: bool| {
            let hexes = (0..SIZE[0] * SIZE[1]).filter(|&t| is_land(t) == land);
            hexes
                .map(|t| (middle(t)[0] - x).hypot(middle(t)[1] - y))
                .fold(f32::MAX, f32::min)
        };
        let inland = 0.5 * (near(false) - near(true));
        [(128. + 8. * inland).clamp(0., 255.) as u8, 0, 160, 0]
    });
    let mut board = small_board(&gpu, &packet.to_string(), (size, texels.collect()));
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    let mut highest = f32::MIN;
    for lean in [50., 90.] {
        board.set_view([x, y], 1.25, lean, 0., [720., 450.]);
        for seconds in [3., 11., 19.] {
            board.update_fish("[0,[]]").unwrap();
            let without = gpu.picture_at(&mut board, [720, 450], seconds);
            let fish = serde_json::json!([0, [tile]]).to_string();
            board.update_fish(&fish).unwrap();
            let with = gpu.picture_at(&mut board, [720, 450], seconds);
            let mut changed = 0;
            for (px, py, p) in with.enumerate_pixels() {
                if p == without.get_pixel(px, py) {
                    continue;
                }
                changed += 1;
                let (at, _) = board.pick([px as f32 + 0.5, py as f32 + 0.5]).unwrap();
                highest = highest.max(board.ground(at[0], at[1]));
            }
            assert!(changed > 40, "{changed} pixels at {seconds} s");
        }
    }
    // The bed of the sea is flat at -1.4, and rises where the coast begins.
    println!("the highest ground under a fish: {highest}");
    assert!(highest < -1., "{highest}");
}

/// The same school beside known sea and beside unknown land in the east: there it goes into the fog with its water.
#[test]
fn fish_go_into_the_fog_of_war_with_their_water() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tile = 5 * SIZE[0] + 5;
    let [x, y] = middle(tile);
    // How much the fish change the picture in the west of their hex and in the east, over most of a lap.
    let seen = |board: &mut Board| {
        board.set_view([x, y], 2.4, 90., 0., [720., 450.]);
        let mut sum = [0f32; 2];
        for seconds in (1..14).map(|k| k as f32 * 2.5) {
            let [without, with] = [vec![], vec![tile]].map(|tiles| {
                board
                    .update_fish(&serde_json::json!([0, tiles]).to_string())
                    .unwrap();
                gpu.picture_at(board, [720, 450], seconds)
            });
            for ((px, _, a), b) in with.enumerate_pixels().zip(without.pixels()) {
                let change = (0..3).map(|k| f32::from(a[k].abs_diff(b[k]))).sum::<f32>();
                let east = (px as f32 - 360.) / 2.4;
                if east.abs() > 14. {
                    sum[usize::from(east > 0.)] += change;
                }
            }
        }
        sum
    };
    let open = seen(&mut sea(&gpu, [-1, -1], -99.));
    let fogged = seen(&mut sea(&gpu, [-1, tile + 1], -99.));
    assert!(open.iter().all(|&s| s > 5000.), "{open:?}");
    assert!(
        fogged[1] < 0.6 * open[1],
        "over the fog: {fogged:?}, {open:?}"
    );
    assert!(
        fogged[0] > 0.8 * open[0],
        "gone in clear water: {fogged:?}, {open:?}"
    );
}

/// Draws a school close, at the normal zoom, from far, and low, into the folder `LEGATUM_BOARD`.
#[test]
#[ignore = "draws pictures to look at"]
fn fish_pictures() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let mut board = sea(&gpu, [-1, -1], -99.);
    let tiles = [36, 38, 40, 42, 64, 66, 68];
    let works: Vec<_> = [(38, false), (40, true)]
        .map(|(tile, upgraded)| serde_json::json!({"tile": tile, "kind": "FishingBoats", "upgraded": upgraded, "pillaged": false}))
        .into();
    board
        .update_improvements(&serde_json::json!([0, works]).to_string())
        .unwrap();
    board
        .update_fish(&serde_json::json!([0, tiles]).to_string())
        .unwrap();
    gpu.packs(&mut board);
    let [x, y] = middle(tiles[2]);
    for (name, zoom, lean) in [
        ("close", 2.4, 50.),
        ("normal", 1.25, 50.),
        ("far", 0.62, 50.),
        ("low", 1.25, 20.),
    ] {
        board
            .set_view([x, y], zoom, lean, 0., [720., 450.])
            .unwrap();
        gpu.picture_at(&mut board, [1440, 900], 9.)
            .save(folder.join(format!("{name}.png")))
            .unwrap();
    }
    // The opening zoom with a school on every hex, so that some of them ripple, on a plain screen and on a sharp one.
    let all: Vec<_> = (0..SIZE[0] * SIZE[1]).collect();
    board
        .update_fish(&serde_json::json!([0, all]).to_string())
        .unwrap();
    board.set_view([x, y], 0.9, 50., 0., [720., 450.]);
    for (sharp, half) in (0..12).map(|k| (1 + k / 6, 18 + k % 6)) {
        gpu.picture_at(&mut board, [720 * sharp, 450 * sharp], half as f32 / 2.)
            .save(folder.join(format!("opening-{sharp}x-{half}.png")))
            .unwrap();
    }
}

/// Mineral outcrops appear only on tiles whose seat view names a resource, show distinct visible
/// outcrops on every mineral's own tile in both sight and remembered fog, wash their outcrop pixels
/// in fog, and disappear cleanly on seat switch.
#[test]
fn mineral_deposits_show_only_when_revealed_and_fade_in_fog() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles_for = |live: bool| {
        (0..SIZE[0] * SIZE[1])
            .map(|i| {
                let (c, r) = (i % SIZE[0], i / SIZE[0]);
                let t = if r == 4 && (3..=8).contains(&c) {
                    "Hills"
                } else {
                    "Grassland"
                };
                Some((t, live, 0u8))
            })
            .collect::<Vec<_>>()
    };
    let resources = [
        (4 * SIZE[0] + 3, "Stone"),
        (4 * SIZE[0] + 4, "Copper"),
        (4 * SIZE[0] + 5, "Iron"),
        (4 * SIZE[0] + 6, "Coal"),
        (4 * SIZE[0] + 7, "Niter"),
        (4 * SIZE[0] + 8, "Silicon"),
    ];
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let make = |live: bool, res: &[(i32, &str)]| {
        let packet = serde_json::json!({
            "format": FORMAT,
            "seat": 0,
            "size": SIZE,
            "tiles": tiles_for(live),
            "wonders": [],
            "resources": res,
        })
        .to_string();
        small_board(&gpu, &packet, (size, dry.clone()))
    };
    let view = [
        middle(4 * SIZE[0] + 5)[0] + 30.,
        middle(4 * SIZE[0] + 5)[1],
        1.4,
        50.,
        0.,
    ];
    let mut plain_live = make(true, &[]);
    let mut revealed_live = make(true, &resources);
    let mut plain_fog = make(false, &[]);
    let mut revealed_fog = make(false, &resources);
    let across = plain_live
        .set_view([view[0], view[1]], view[2], view[3], view[4], [720., 450.])
        .unwrap();
    let img_plain_live = see(&gpu, &mut plain_live, view);
    let img_revealed_live = see(&gpu, &mut revealed_live, view);
    let img_plain_fog = see(&gpu, &mut plain_fog, view);
    let img_revealed_fog = see(&gpu, &mut revealed_fog, view);
    let pixel_diff = |a: image::Rgba<u8>, b: image::Rgba<u8>, thresh: u8| {
        (0..3).any(|k| a[k].abs_diff(b[k]) > thresh)
    };

    // Check each mineral tile individually inside its own projected screen bounding box against its plain control.
    for &(tile, kind) in &resources {
        let [mx, my] = middle(tile);
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
        for (dx, dy, dz) in [
            (-28., -28., 0.),
            (28., -28., 0.),
            (-28., 28., 0.),
            (28., 28., 0.),
            (-28., -28., 20.),
            (28., 28., 20.),
        ] {
            let p = across.project_point3(glam::vec3(mx + dx, my + dy, dz));
            let u = ((0.5 + 0.5 * p.x) * 1440. - 0.5).clamp(0., 1439.) as u32;
            let v = ((0.5 - 0.5 * p.y) * 900. - 0.5).clamp(0., 899.) as u32;
            x0 = x0.min(u);
            y0 = y0.min(v);
            x1 = x1.max(u);
            y1 = y1.max(v);
        }
        let mut live_outcrop = 0usize;
        let mut fog_outcrop = 0usize;
        let mut washed_outcrop = 0usize;
        for v in y0..=y1 {
            for u in x0..=x1 {
                let pl = *img_plain_live.get_pixel(u, v);
                let rl = *img_revealed_live.get_pixel(u, v);
                let pf = *img_plain_fog.get_pixel(u, v);
                let rf = *img_revealed_fog.get_pixel(u, v);
                if pixel_diff(pl, rl, 10) {
                    live_outcrop += 1;
                    if pixel_diff(rl, rf, 10) {
                        washed_outcrop += 1;
                    }
                }
                if pixel_diff(pf, rf, 8) {
                    fog_outcrop += 1;
                }
            }
        }
        assert!(
            live_outcrop >= 120,
            "{kind} (tile {tile}) live outcrop too faint vs plain control: only {live_outcrop} pixels"
        );
        assert!(
            fog_outcrop >= 100,
            "{kind} (tile {tile}) remembered outcrop missing vs plain fog control: only {fog_outcrop} pixels"
        );
        assert!(
            washed_outcrop * 2 >= live_outcrop,
            "{kind} (tile {tile}) outcrop pixels did not wash in fog: {washed_outcrop} / {live_outcrop}"
        );
    }

    // Switching to another seat without revealed resources removes every outcrop cleanly.
    let no_res = serde_json::json!({
        "format": FORMAT,
        "seat": 1,
        "size": SIZE,
        "tiles": tiles_for(true),
        "wonders": [],
        "resources": [],
    })
    .to_string();
    revealed_live.update(&gpu.device, &no_res).unwrap();
    revealed_live
        .update_shores(
            &gpu.device,
            &gpu.queue,
            size,
            [0, 0, size[0], size[1]],
            &dry,
        )
        .unwrap();
    let img_cleared = see(&gpu, &mut revealed_live, view);
    let cleared_diff = img_plain_live
        .pixels()
        .zip(img_cleared.pixels())
        .filter(|(a, b)| pixel_diff(**a, **b, 8))
        .count();
    assert_eq!(
        cleared_diff, 0,
        "switching to a seat without revealed resources must leave no outcrops"
    );
}

/// Deposits on explored land beside unknown land fade into the fog with their ground via
/// `scatter::PROP`, and no deposit on unseen (unexplored) land is accepted or drawn.
#[test]
fn mineral_deposit_beside_unknown_land_fades_into_fog() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    // Explored land north of row 4, with three mineral hexes on row 4 jutting south into
    // unknown land so their southern outcrops sit directly inside the fog edge.
    let minerals = [
        (4 * SIZE[0] + 3, "Iron"),
        (4 * SIZE[0] + 5, "Coal"),
        (4 * SIZE[0] + 7, "Copper"),
    ];
    let frontier_known = |i: i32| {
        let (c, r) = (i % SIZE[0], i / SIZE[0]);
        r < 4 || (r == 4 && (c == 3 || c == 5 || c == 7))
    };
    let make_packet = |known_fn: &dyn Fn(i32) -> bool, res: &[(i32, &str)]| {
        let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
            .map(|i| known_fn(i).then_some(("Grassland", true, 0u8)))
            .collect();
        serde_json::json!({
            "format": FORMAT,
            "seat": 0,
            "size": SIZE,
            "tiles": tiles,
            "wonders": [],
            "resources": res,
        })
        .to_string()
    };
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);

    // A packet naming a deposit on an unexplored (unseen) tile must be rejected outright.
    let unseen_tile = 5 * SIZE[0] + 5;
    assert!(!frontier_known(unseen_tile));
    let forged = make_packet(&frontier_known, &[(unseen_tile, "Iron")]);
    let mut probe = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    assert!(
        probe.update(&gpu.device, &forged).is_err(),
        "Board::update must reject a deposit on unexplored land"
    );

    let mut frontier_with = small_board(
        &gpu,
        &make_packet(&frontier_known, &minerals),
        (size, dry.clone()),
    );
    let mut frontier_bare = small_board(
        &gpu,
        &make_packet(&frontier_known, &[]),
        (size, dry.clone()),
    );
    let mut open_with = small_board(
        &gpu,
        &make_packet(&|_| true, &minerals),
        (size, dry.clone()),
    );
    let mut open_bare = small_board(&gpu, &make_packet(&|_| true, &[]), (size, dry.clone()));
    let mut all_fog = small_board(&gpu, &make_packet(&|_| false, &[]), (size, dry));

    let view = [
        middle(4 * SIZE[0] + 5)[0],
        middle(4 * SIZE[0] + 5)[1] + 12.,
        2.0,
        90.,
        0.,
    ];
    let [fw, fb, ow, ob, fog] = [
        &mut frontier_with,
        &mut frontier_bare,
        &mut open_with,
        &mut open_bare,
        &mut all_fog,
    ]
    .map(|b| see(&gpu, b, view));

    let mut open_outcrop_px = 0usize;
    let mut fogged_outcrop_px = 0usize;
    let mut standing_out = 0usize;
    let mut edge_outcrop_px = 0usize;
    let mut open_edge_vs_fog = 0f64;
    let mut frontier_edge_vs_fog = 0f64;
    let mut unseen_diff = 0usize;
    for y in 0..900u32 {
        for x in 0..1440u32 {
            // World XY under straight-down 90° view (2.0 CSS zoom * 2x DPR = 4.0 px/unit).
            let wx = view[0] + (x as f32 - 720.) / 4.0;
            let wy = view[1] + (y as f32 - 450.) / 4.0;
            let near_known = (0..SIZE[0] * SIZE[1])
                .filter(|&t| frontier_known(t))
                .any(|t| {
                    let [mx, my] = middle(t);
                    (mx - wx).hypot(my - wy) < 34.
                });
            if !near_known && apart(&fw, &fb, x, y) > 0.5 {
                unseen_diff += 1;
            }
            if apart(&ow, &ob, x, y) > 18. {
                open_outcrop_px += 1;
                let ground_vs_fog = apart(&fb, &fog, x, y);
                if ground_vs_fog < 2.0 {
                    fogged_outcrop_px += 1;
                    if apart(&fw, &fog, x, y) > 12. {
                        standing_out += 1;
                    }
                }
                if ground_vs_fog < 40.0 {
                    edge_outcrop_px += 1;
                    open_edge_vs_fog += f64::from(apart(&ow, &fog, x, y));
                    frontier_edge_vs_fog += f64::from(apart(&fw, &fog, x, y));
                }
            }
        }
    }
    let open_edge_mean = open_edge_vs_fog / edge_outcrop_px.max(1) as f64;
    let frontier_edge_mean = frontier_edge_vs_fog / edge_outcrop_px.max(1) as f64;
    println!(
        "deposit fog check: open_px={open_outcrop_px}, fogged_px={fogged_outcrop_px}, \
         standing_out={standing_out}, edge_px={edge_outcrop_px}, \
         open_edge_vs_fog={open_edge_mean:.1}, frontier_edge_vs_fog={frontier_edge_mean:.1}, \
         unseen_diff={unseen_diff}"
    );
    assert!(
        open_outcrop_px >= 600,
        "expected visible mineral outcrops on open control, got {open_outcrop_px} pixels"
    );
    assert!(
        fogged_outcrop_px >= 50,
        "expected outcrops to overlap fogged ground on jutting frontier hexes, got {fogged_outcrop_px} pixels"
    );
    assert!(
        standing_out < 10,
        "deposits beside unknown land stood out of the fog at {standing_out} pixels"
    );
    assert!(
        edge_outcrop_px >= 200,
        "expected outcrops in the fog transition band, got {edge_outcrop_px} pixels"
    );
    assert!(
        frontier_edge_mean < open_edge_mean * 0.65,
        "deposits in the fog edge did not fade toward fog: frontier {frontier_edge_mean:.1} vs open {open_edge_mean:.1}"
    );
    assert_eq!(
        unseen_diff, 0,
        "no deposit pixels may appear on unseen land (found {unseen_diff})"
    );
}

/// On flat land with a widest-base unit (`Tank`, base radius 20) standing on every mineral tile,
/// outcrops stay visible beside it and never come up under it.
#[test]
fn mineral_deposits_clear_wide_unit_bases_and_stay_visible() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let tiles = vec![Some(("Grassland", true, 0u8)); (SIZE[0] * SIZE[1]) as usize];
    let resources = [
        (4 * SIZE[0] + 3, "Stone"),
        (4 * SIZE[0] + 4, "Copper"),
        (4 * SIZE[0] + 5, "Iron"),
        (4 * SIZE[0] + 6, "Coal"),
        (4 * SIZE[0] + 7, "Niter"),
        (4 * SIZE[0] + 8, "Silicon"),
    ];
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let make = |res: &[(i32, &str)]| {
        let packet = serde_json::json!({
            "format": FORMAT,
            "seat": 0,
            "size": SIZE,
            "tiles": tiles,
            "wonders": [],
            "resources": res,
        })
        .to_string();
        let mut board = small_board(&gpu, &packet, (size, dry.clone()));
        let units: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(idx, _)| {
                serde_json::json!({
                    "id": idx + 1,
                    "kind": "Tank",
                    "faction": "Rome",
                    "color": [180, 48, 42, 255],
                })
            })
            .collect();
        board
            .update_units(&serde_json::json!([0, units]).to_string())
            .unwrap();
        gpu.packs(&mut board);
        let mut poses = Vec::new();
        for (idx, &(tile, _)) in resources.iter().enumerate() {
            let [mx, my] = middle(tile);
            poses.extend_from_slice(&[
                idx as f32,
                tile as f32,
                mx,
                my,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                mx,
                my,
                0.,
                0.,
            ]);
        }
        assert_eq!(board.pose_units(&poses).len(), resources.len());
        board
    };
    let view = [
        middle(4 * SIZE[0] + 5)[0] + 30.,
        middle(4 * SIZE[0] + 5)[1],
        1.5,
        90.,
        0.,
    ];
    let mut plain = make(&[]);
    let mut with_deposits = make(&resources);
    let across = plain
        .set_view([view[0], view[1]], view[2], view[3], view[4], [720., 450.])
        .unwrap();
    let img_plain = see(&gpu, &mut plain, view);
    let img_deposits = see(&gpu, &mut with_deposits, view);
    let pixel_diff = |a: image::Rgba<u8>, b: image::Rgba<u8>, thresh: u8| {
        (0..3).any(|k| a[k].abs_diff(b[k]) > thresh)
    };
    for &(tile, kind) in &resources {
        let [mx, my] = middle(tile);
        let center_p = across.project_point3(glam::vec3(mx, my, 0.));
        let edge_p = across.project_point3(glam::vec3(mx + 19.0, my, 0.));
        let cx = (0.5 + 0.5 * center_p.x) * 1440. - 0.5;
        let cy = (0.5 - 0.5 * center_p.y) * 900. - 0.5;
        let base_px = ((0.5 + 0.5 * edge_p.x) * 1440. - 0.5 - cx).abs();
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
        for (dx, dy) in [(-31., -31.), (31., -31.), (-31., 31.), (31., 31.)] {
            let p = across.project_point3(glam::vec3(mx + dx, my + dy, 0.));
            let u = ((0.5 + 0.5 * p.x) * 1440. - 0.5).clamp(0., 1439.) as u32;
            let v = ((0.5 - 0.5 * p.y) * 900. - 0.5).clamp(0., 899.) as u32;
            x0 = x0.min(u);
            y0 = y0.min(v);
            x1 = x1.max(u);
            y1 = y1.max(v);
        }
        let mut outside_diff = 0usize;
        let mut inside_base_diff = 0usize;
        for v in y0..=y1 {
            for u in x0..=x1 {
                let d = (u as f32 - cx).hypot(v as f32 - cy);
                if pixel_diff(
                    *img_plain.get_pixel(u, v),
                    *img_deposits.get_pixel(u, v),
                    14,
                ) {
                    // Its shadow may fall there, which only darkens the ground.
                    let [a, b] =
                        [&img_plain, &img_deposits].map(|a| a.get_pixel(u, v).0.map(f32::from));
                    let light = (b[0] + b[1] + b[2]) / (a[0] + a[1] + a[2]).max(1.);
                    let shadow = light < 1. && (0..3).all(|k| (b[k] - light * a[k]).abs() < 14.);
                    if d < base_px - 2.0 {
                        inside_base_diff += usize::from(!shadow);
                    } else {
                        outside_diff += 1;
                    }
                }
            }
        }
        assert!(
            outside_diff >= 45,
            "{kind} (tile {tile}) outcrop not visible beside Tank base: only {outside_diff} pixels"
        );
        assert_eq!(
            inside_base_diff, 0,
            "{kind} (tile {tile}) outcrop came up under the Tank: {inside_base_diff} changed pixels inside its ring"
        );
    }
}

/// Render mineral deposit stills at zoom 0.9 and closer on both Hills and flat land,
/// alone, with an infantry unit (base 10.84), and with a widest-base unit (Tank, base 20).
#[test]
#[ignore = "draws pictures to look at"]
fn mineral_deposit_stills() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let out_dir = PathBuf::from(
        std::env::var("LEGATUM_DEPOSIT_SHOTS").unwrap_or_else(|_| "/tmp/deposit-stills".into()),
    );
    std::fs::create_dir_all(&out_dir).unwrap();
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| {
            let (c, r) = (i % SIZE[0], i / SIZE[0]);
            let t = if r == 4 && (3..=8).contains(&c) {
                "Hills"
            } else {
                "Grassland"
            };
            Some((t, true, 0u8))
        })
        .collect();
    let minerals = ["Stone", "Copper", "Iron", "Coal", "Niter", "Silicon"];
    let mut resources: Vec<(i32, &str)> = Vec::new();
    for (k, &m) in minerals.iter().enumerate() {
        resources.push((4 * SIZE[0] + 3 + k as i32, m));
    }
    for (k, &m) in minerals.iter().enumerate() {
        resources.push((5 * SIZE[0] + 3 + k as i32, m));
    }
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((size[0] * size[1]) as usize);
    let packet = serde_json::json!({
        "format": FORMAT,
        "seat": 0,
        "size": SIZE,
        "tiles": tiles,
        "wonders": [],
        "resources": resources,
    })
    .to_string();
    let mut board = small_board(&gpu, &packet, (size, dry));

    let aim_all = [
        0.5 * (middle(4 * SIZE[0] + 5)[0] + middle(5 * SIZE[0] + 6)[0]),
        0.5 * (middle(4 * SIZE[0] + 5)[1] + middle(5 * SIZE[0] + 6)[1]),
    ];
    let aim_west = [
        middle(4 * SIZE[0] + 4)[0] + 15.,
        0.5 * (middle(4 * SIZE[0] + 4)[1] + middle(5 * SIZE[0] + 4)[1]),
    ];
    let aim_east = [
        middle(4 * SIZE[0] + 7)[0] + 15.,
        0.5 * (middle(4 * SIZE[0] + 7)[1] + middle(5 * SIZE[0] + 7)[1]),
    ];

    let set_units = |board: &mut Board, kind: Option<&str>| {
        let Some(kind) = kind else {
            board.update_units("[0,[]]").unwrap();
            board.pose_units(&[]);
            return;
        };
        let units: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(idx, _)| {
                serde_json::json!({
                    "id": idx + 1,
                    "kind": kind,
                    "faction": "Rome",
                    "color": [180, 48, 42, 255],
                })
            })
            .collect();
        board
            .update_units(&serde_json::json!([0, units]).to_string())
            .unwrap();
        gpu.packs(board);
        let mut poses = Vec::new();
        for (idx, &(tile, _)) in resources.iter().enumerate() {
            let [mx, my] = middle(tile);
            poses.extend_from_slice(&[
                idx as f32,
                tile as f32,
                mx,
                my,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                0.,
                mx,
                my,
                0.,
                0.,
            ]);
        }
        assert_eq!(board.pose_units(&poses).len(), resources.len());
    };

    for (tag, unit_kind) in [
        ("alone", None),
        ("infantry", Some("Spearman")),
        ("tank", Some("Tank")),
    ] {
        set_units(&mut board, unit_kind);
        let shot09 = see(&gpu, &mut board, [aim_all[0], aim_all[1], 0.9, 50., 0.]);
        shot09
            .save(out_dir.join(format!("zoom09-{tag}.png")))
            .unwrap();
        let shot18 = see(&gpu, &mut board, [aim_all[0], aim_all[1], 1.8, 50., 0.]);
        shot18
            .save(out_dir.join(format!("close18-{tag}.png")))
            .unwrap();
    }
    // Extra close-up inspection frames for widest-base Tank clearance (Stone/Copper/Iron and Coal/Niter/Silicon).
    set_units(&mut board, Some("Tank"));
    let west = see(&gpu, &mut board, [aim_west[0], aim_west[1], 2.4, 50., 0.]);
    west.save(out_dir.join("close24-tank-stone-copper-iron.png"))
        .unwrap();
    let east = see(&gpu, &mut board, [aim_east[0], aim_east[1], 2.4, 50., 0.]);
    east.save(out_dir.join("close24-tank-coal-niter-silicon.png"))
        .unwrap();
}

#[test]
fn paint_ground_matches_full_frame_loop_pixel_for_pixel() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let size = [720, 450];
    let tile_grid = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let dry = [255, 0, 90, 0].repeat((tile_grid[0] * tile_grid[1]) as usize);
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| {
            let terrain = match i % 4 {
                0 => "Plains",
                1 => "Grassland",
                2 => "Hills",
                _ => "Desert",
            };
            Some((terrain, true, 0u8))
        })
        .collect();
    let packet = serde_json::json!({
        "format": FORMAT,
        "seat": 0,
        "size": SIZE,
        "tiles": tiles,
        "wonders": [],
    })
    .to_string();
    let aim = middle(4 * SIZE[0] + 4);

    let mut via_paint_ground = small_board(&gpu, &packet, (tile_grid, dry.clone()));
    via_paint_ground
        .set_view(aim, 1.4, 50., 0., [360., 225.])
        .unwrap();
    let mut batches = 1;
    while via_paint_ground.paint_ground(&gpu.device, &gpu.queue, size, 0.) {
        batches += 1;
        assert!(batches < 200, "never painted");
    }
    let fast_img = gpu.picture(&mut via_paint_ground, size);

    // Its shaders have not been used ahead of the first frame either.
    let cold = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    let mut via_full_draw = lay(&gpu, cold, &packet, (tile_grid, dry));
    gpu.packs(&mut via_full_draw);
    via_full_draw
        .set_view(aim, 1.4, 50., 0., [360., 225.])
        .unwrap();
    let target = gpu.target(size);
    let view = target.create_view(&Default::default());
    let mut frames = 0;
    loop {
        via_full_draw.draw(&gpu.device, &gpu.queue, &view, size, 0.);
        frames += 1;
        if !via_full_draw.painting() {
            break;
        }
        assert!(frames < 200, "never painted");
    }
    let full_img = gpu.read(&target);
    assert_eq!(
        fast_img.as_raw(),
        full_img.as_raw(),
        "paint_ground + single draw must match multi-frame draw pixel for pixel (frames={frames})"
    );
    // The first picture paints one batch and each after it three, or the player waits longer for a new map.
    assert!(batches > 4, "{batches} batches tell nothing");
    assert!(
        frames <= 1 + (batches - 1_usize).div_ceil(3),
        "{frames} {batches}"
    );
}

#[test]
fn switching_quality_keeps_the_view_and_restores_the_full_picture() {
    let Some(gpu) = gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let (land, known) = land(|i| i % 4 != 0);
    let mut board = small_board(&gpu, &land, shores(&known, 24., [0; 4]));
    let size = [721, 451];
    board
        .set_view([380., 240.], 1.25, 50., 30., size.map(|n| n as f32))
        .unwrap();
    let high = gpu.picture(&mut board, size);
    assert!(board.high_quality());
    board.set_low_quality(&gpu.device, true);
    assert!(!board.high_quality());
    let low = gpu.picture(&mut board, size);
    assert!(high != low);
    board.set_low_quality(&gpu.device, false);
    assert!(board.high_quality());
    assert!(gpu.picture(&mut board, size) == high);
}

/// A scholar's cart shows in the colour of the empire that sends him, and his pack is asked for only then.
#[test]
fn a_scholars_cart_wears_his_empires_colour() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let from = 4 * SIZE[0] + 3;
    let path: Vec<i32> = (from..from + 4).collect();
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles});
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
    let texels = [248, 0, 160, 0].repeat((size[0] * size[1]) as usize);
    let shot = |scholar: serde_json::Value| {
        let mut board = bare_board(&gpu, &land.to_string(), (size, texels.clone()));
        let mut roads = vec![0u8; (SIZE[0] * SIZE[1]) as usize];
        for &t in &path {
            roads[t as usize] = u8::from(t < from + 3) | u8::from(t > from) << 3;
        }
        board.update_roads(&roads).unwrap();
        let [x, y] = middle(from + 1);
        let view = [x + 30., y];
        board.set_view(view, 2.4, 50., 0., [720., 450.]).unwrap();
        let row =
            serde_json::json!([0, [{"path": path, "load": 1, "era": 0, "scholar": scholar}], []]);
        board.update_caravans(&row.to_string()).unwrap();
        let wanted = board.packs_wanted();
        let asks = |name: &str| wanted.iter().any(|w| w == name);
        assert_eq!(asks("scholars"), !scholar.is_null());
        assert_eq!(asks("caravans"), scholar.is_null());
        gpu.packs(&mut board);
        gpu.picture_at(&mut board, [1440, 900], 0.)
    };
    let [red, blue] = [[200, 30, 30], [30, 60, 200]].map(|c| shot(serde_json::json!(c)));
    // The same cart in the same place: only its cloth differs, and that takes the colour.
    let differ: Vec<_> = (red.pixels().zip(blue.pixels()))
        .filter(|(a, b)| a.0[0].abs_diff(b.0[0]) > 40)
        .collect();
    assert!((40..3000).contains(&differ.len()), "{}", differ.len());
    let right = |(a, b): &&(&image::Rgba<u8>, &image::Rgba<u8>)| a.0[0] > a.0[2] && b.0[2] > b.0[0];
    let right = differ.iter().filter(right).count();
    assert!(right * 10 > differ.len() * 9, "{right} of {}", differ.len());
    shot(serde_json::Value::Null);
}
