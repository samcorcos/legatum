//! The tabletop, drawn off screen from its packets.
use legatum_render::{Board, board::packets::FORMAT};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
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
            ("Plains", "plains/texture-1024.png"),
            ("Grassland", "grassland/texture-variety-1024.png"),
            ("Desert", "desert/texture-variety-1024.png"),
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
            let folder = app().join("map-gpu/board").join(name);
            let Ok(entries) = std::fs::read_dir(&folder) else {
                eprintln!("No pack {name}");
                continue;
            };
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

fn small_board(gpu: &Gpu, land: &str, (size, texels): ([u32; 2], Vec<u8>)) -> Board {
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
    gpu.packs(&mut board);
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

/// Whatever lies on a hex the seat has not explored, no pixel shows it: no shore, slope, shadow or pick.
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
    // Roads that lead off into the unknown, and over rivers.
    let roads: Vec<u8> = (0..known.len())
        .map(|i| if known[i] { (i * 13 % 64) as u8 } else { 0 })
        .collect();
    for board in &mut boards {
        board.update_roads(&roads).unwrap();
        // The road of a hex the seat has not explored never gets this far.
        let mut told = roads.clone();
        told[known.iter().position(|k| !k).unwrap()] = 1;
        assert!(board.update_roads(&told).is_err());
        // Nor does a wonder nobody has shown him.
        let mut told: serde_json::Value = serde_json::from_str(&packet).unwrap();
        let hidden = known.iter().position(|k| !k).unwrap();
        told["wonders"] = serde_json::json!([[hidden, "Uluru"]]);
        assert!(board.update(&gpu.device, &told.to_string()).is_err());
    }
    for view in VIEWS {
        let [first, rest @ ..] = boards.each_mut().map(|b| see(&gpu, b, view));
        let bare = first.pixels().filter(|p| p[0] < 70 && p[2] < 40).count();
        assert!(
            bare > 20_000,
            "{view:?} hardly shows the table, {bare} pixels"
        );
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
    let (mut vivid, mut faded, mut n) = (0, 0, 0);
    for (a, b) in live.pixels().zip(old.pixels()).filter(|(a, b)| a != b) {
        (vivid, faded, n) = (vivid + color(a), faded + color(b), n + 1);
    }
    assert!(n > 400_000, "only {n} pixels differ");
    assert!(
        faded * 2 < vivid,
        "color {} in sight, {} remembered",
        vivid / n,
        faded / n
    );
}

/// Writes the four views of the small board to the folder `LEGATUM_BOARD_PICTURES`.
#[test]
#[ignore = "draws pictures to look at"]
fn pictures() {
    let folder = std::env::var("LEGATUM_BOARD_PICTURES").expect("LEGATUM_BOARD_PICTURES");
    let gpu = gpu().expect("graphics");
    let (packet, known) = land(|i| i % 3 != 0);
    let mut board = small_board(&gpu, &packet, shores(&known, 1e9, [0; 4]));
    let roads: Vec<u8> = (0..known.len())
        .map(|i| if known[i] && i % 4 == 0 { 9 } else { 0 })
        .collect();
    board.update_roads(&roads).unwrap();
    for (n, view) in VIEWS.into_iter().enumerate() {
        let picture = see(&gpu, &mut board, view);
        picture
            .save(Path::new(&folder).join(format!("land-{n}.png")))
            .unwrap();
    }
}
