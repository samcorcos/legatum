//! The tabletop, drawn off screen from its packets.
use legatum_render::{Board, board::packets::FORMAT};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wgpu::{Device, Extent3d, Queue, TexelCopyTextureInfo, Texture, TextureFormat, TextureUsages};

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

    /// The 2D map's own paintings, installed by name.
    fn grounds(&self, board: &mut Board) {
        for (name, file) in [
            ("Plains", "plains/texture-1024.webp"),
            ("Grassland", "grassland/texture-variety-1024.webp"),
            ("Desert", "desert/texture-variety-1024.webp"),
            ("Tundra", "tundra/texture-1024.webp"),
        ] {
            let tile = image::open(app().join("terrain/ground").join(file))
                .unwrap()
                .to_rgba8();
            board
                .install_ground(&self.device, &self.queue, name, |to| self.send(to, &tile))
                .unwrap();
        }
    }

    fn packs(&self, board: &mut Board) {
        self.install(board, &board.packs_wanted());
    }

    fn install(&self, board: &mut Board, names: &[String]) {
        for name in names {
            let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/tabletop")
                .join(name);
            let entries = std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{name}: {e}"));
            let files: BTreeMap<_, _> = entries
                .map(|e| e.unwrap())
                .map(|e| {
                    (
                        e.file_name().into_string().unwrap(),
                        std::fs::read(e.path()).unwrap(),
                    )
                })
                .collect();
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
        let mut frames = 0;
        loop {
            board.draw(&self.device, &self.queue, &view, size, seconds);
            frames += 1;
            if !board.painting() {
                break;
            }
            assert!(frames < 200, "never painted");
        }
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
/// sharp, "1440 900 2" if it doesn't say.
#[test]
#[ignore = "draws pictures to look at"]
fn pictures() {
    let folder = PathBuf::from(std::env::var("LEGATUM_BOARD").unwrap());
    let gpu = gpu().unwrap();
    let [wide, high, density] = screen("1440 900 2");
    let mut board = packets(&gpu, &folder);
    for (name, [x, y, zoom, lean, turn]) in views(&folder) {
        board
            .set_view([x, y], zoom, lean, turn, [wide, high])
            .unwrap();
        let size = [wide, high].map(|v| (v * density) as u32);
        gpu.picture(&mut board, size)
            .save(folder.join(format!("{name}.png")))
            .unwrap();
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
    let read = |name: &str| -> Vec<f32> {
        bytemuck::pod_collect_to_vec(&std::fs::read(folder.join(name)).unwrap())
    };
    let rate = std::env::var("LEGATUM_RATE").map_or(60., |r| r.parse().unwrap());
    let still = read("poses.bin").len();
    for (n, rows) in read("film.bin").chunks(still).enumerate() {
        board.pose_units(rows);
        gpu.picture_at(&mut board, size, n as f32 / rate)
            .save(folder.join(format!("frame-{n:04}.png")))
            .unwrap();
    }
}

/// The camera at share `t` of one movement: hold, pan, sweep, zoom or turn.
fn camera(moves: &str, [x, y, zoom, lean]: [f32; 4], t: f32) -> [f32; 5] {
    let swing = (std::f32::consts::TAU * t).sin();
    match moves {
        "pan" => [x - 300. + 600. * t, y, zoom, lean, 0.],
        "sweep" => [x + 700. * swing, y + 250. * swing, zoom, lean, 0.],
        "zoom" => [x, y, zoom * 2f32.powf(swing), lean, 0.],
        "turn" => [x, y, zoom, lean, 180. * t],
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
/// packets of the same game a turn later.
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

/// A shore field, with `under` on whatever lies deeper than `deep` units in unknown land.
fn shores(known: &[bool], deep: f32, under: [u8; 4]) -> ([u32; 2], Vec<u8>) {
    let size = [
        ((SIZE[0] as f32 + 0.5) * 62.353_83 / 2.).ceil() as u32,
        (((SIZE[1] - 1) as f32 * 54. + 72.) / 2.).ceil() as u32,
    ];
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

fn small_board(gpu: &Gpu, land: &str, shore: ([u32; 2], Vec<u8>)) -> Board {
    let mut board = bare_board(gpu, land, shore);
    gpu.packs(&mut board);
    board
}

/// The same without a single model.
fn bare_board(gpu: &Gpu, land: &str, (size, texels): ([u32; 2], Vec<u8>)) -> Board {
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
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
    // A Medieval town of the second size, and an Ancient hamlet.
    let cities = serde_json::json!([
        0,
        [
            [spots[0], 1, 1, 3, "Rome", 0, 0],
            [spots[5], 2, 0, 1, null, 0, 0],
        ]
    ]);
    board.update_cities(&cities.to_string()).unwrap();
    let sites = serde_json::json!([0, [[spots[9], "MaribDam", 2], [spots[12], "Fab18"]]]);
    board.update_landmarks(&sites.to_string()).unwrap();
    assert_eq!(
        board.packs_ahead(),
        [
            "landmark-maribdam",
            "town-ancient-town",
            "town-medieval-metropolis",
            "town-renaissance-town",
        ]
    );
}

/// When another player takes the board, no frame shows the last one's ground: each is what a board that never knew the
/// last player draws.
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
    for view in VIEWS {
        let mut taken = small_board(&gpu, &first, own.clone());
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
        // About as `washed` in light.wgsl pales a colour, before any light falls on it.
        let washed = |c: [f32; 3]| {
            let grey = 0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2];
            let t = ((grey - 0.35) / 0.27).clamp(0., 1.);
            let own = 0.33 * (1. - t * t * (3. - 2. * t));
            [(0, 0.76), (1, 0.75), (2, 0.68)].map(|(k, paper)| {
                let paper = paper * (1. - own + own * c[k] / grey.max(0.05));
                (0.9 * c[k] + 0.1 * grey) * 0.6 + 0.4 * paper
            })
        };
        let far = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).sum::<f32>();
        let share = |of: &dyn Fn([f32; 3], [f32; 3]) -> bool| {
            own.iter().filter(|[s, r]| of(*s, *r)).count() as f32 / own.len() as f32
        };
        let paler = share(&|s, r| far(washed(s), r) < far(s, r));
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
        let pose = [0., tile, x, y, 0., 0., 2., 0.46, 1., rolled, 0., x, y];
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
    let changed = |image: &image::RgbaImage| {
        actual
            .pixels()
            .zip(image.pixels())
            .filter(|(a, b)| a != b)
            .count()
    };
    assert!(changed(&unturned) > 100, "the wheel turn must be visible");
    assert!(
        changed(&expected) < 20,
        "{} pixels differ",
        changed(&expected)
    );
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

/// One unit in the middle of a small board, `clip` and `share` as in a pose's row.
fn figure(gpu: &Gpu, kind: &str) -> impl FnMut(f32, f32, f32) -> image::RgbaImage {
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    let mut board = small_board(gpu, &land.to_string(), shore);
    let units = serde_json::json!([0, [{"id": 1, "kind": kind, "color": [20, 80, 100, 255]}]]);
    board.update_units(&units.to_string()).unwrap();
    gpu.packs(&mut board);
    let home = SIZE[0] * 4 + 5;
    let [x, y] = middle(home);
    board
        .set_view([x, y - 14.], 2.4, 50., 0., [160., 120.])
        .unwrap();
    move |seconds, clip, share| {
        let row = [0., home as f32, x, y, 0., 0., clip, share, 1., 0., 0., x, y];
        assert_eq!(board.pose_units(&row).len(), 1);
        gpu.picture_at(&mut board, [320, 240], seconds)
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
    // The Musketman has no clip of his own, and breathes.
    for kind in ["Spearman", "Archer", "Rifleman", "Musketman"] {
        let mut draw = figure(&gpu, kind);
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
    assert_eq!(install(150, 174), Ok(()));
    assert!(install(126, 150).is_err());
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
            .map(|i| (i, i, 1, 1, "Sparta", 0, 0))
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

/// A square pole on a hex's middle, as the Walls of a town without houses. Returns the files of its pack.
fn pole(wide: f32, high: f32) -> BTreeMap<String, Vec<u8>> {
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
    let list = serde_json::json!({"format": 1, "paint": {"size": [4, 4]}, "models": {"wall": model}, "lots": []});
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
    let files = pole(10., 20.);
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
                .update_cities(&format!("[0,[[{foot},0,0,1,\"Switzerland\",1,0]]]"))
                .unwrap();
            for name in board
                .packs_wanted()
                .iter()
                .filter(|n| n.starts_with("town-"))
            {
                board
                    .install_pack(&gpu.device, &gpu.queue, name, &pole(wide, HIGH), &grey)
                    .unwrap();
            }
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

/// A Desert hill keeps the sand's warm hue across its slopes—no green hill tint—while shading its lee side cleanly
/// against flat sand.
#[test]
fn desert_hill_keeps_sand_colour_without_green_tint() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let hill = 4 * SIZE[0] + 5;
    let flat = 4 * SIZE[0] + 3;
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| {
            let terrain = if i == hill { "Hills" } else { "Desert" };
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
    let mut board = small_board(&gpu, &packet, (size, dry));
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
