//! The rock of the high mountain ranges comes in a pack of its own, and no range changes under the player's eyes (`board/cliff.rs`,
//! `board/kinds.rs`).
use super::*;

/// A range in the west of which the seat knows so many mountains, at most ten, two others in the south-east, and a rocky Hill
/// against the east end of the first. None lies in cold country.
fn land_with(known: i32) -> String {
    let tiles: Vec<_> = (0..SIZE[0] * SIZE[1])
        .map(|i| match (i % SIZE[0], i / SIZE[0]) {
            (c @ 1..=5, r @ 3..=4) if (r - 3) * 5 + c <= known => ("Mountains", true, 0),
            (9 | 10, 7) => ("Mountains", true, 0),
            (6, 4) => ("Hills", true, 0),
            _ => ("Desert", true, 0),
        })
        .collect();
    serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []})
        .to_string()
}

const CLIFF: &str = "cliff";
const VIEW: [f32; 5] = [330., 240., 1.25, 90., 0.];
/// Far enough off that neither the range nor its shadow shows.
const AWAY: [f32; 5] = [790., 430., 4.8, 90., 0.];

fn inland() -> ([u32; 2], Vec<u8>) {
    let size = shore_size();
    (size, [248, 0, 90, 0].repeat((size[0] * size[1]) as usize))
}

/// A board that had the rock from the start.
fn fresh(gpu: &Gpu, known: i32) -> Board {
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    gpu.install(&mut board, &[CLIFF.into()]);
    lay(gpu, board, &land_with(known), inland())
}

fn asks(list: Vec<String>) -> bool {
    list.iter().any(|n| n == CLIFF)
}

fn apart(a: &image::RgbaImage, b: &image::RgbaImage, part: [std::ops::Range<u32>; 2]) -> usize {
    (a.enumerate_pixels().zip(b.pixels()))
        .filter(|((x, y, a), b)| part[0].contains(x) && part[1].contains(y) && a != b)
        .count()
}

#[test]
fn the_scanned_rock_is_asked_for_by_what_the_seat_knows() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let mut board = Board::new(&gpu.device, TextureFormat::Rgba8Unorm);
    let flat = one_terrain("Plains", |_| Some(true));
    board.update(&gpu.device, &flat).unwrap();
    assert!(!asks(board.packs_wanted()) && !asks(board.packs_ahead()));
    // Any range may prove to be a high one, so the rock is fetched ahead.
    board.update(&gpu.device, &land_with(5)).unwrap();
    assert!(!asks(board.packs_wanted()) && asks(board.packs_ahead()));
    // The one on the screen stays brown, and the rock is asked for all the same.
    board.update(&gpu.device, &land_with(10)).unwrap();
    assert!(asks(board.packs_wanted()) && !asks(board.packs_ahead()));
    gpu.install(&mut board, &[CLIFF.into()]);
    assert!(!asks(board.packs_wanted()) && !asks(board.packs_ahead()));
}

#[test]
fn no_range_changes_while_it_shows_and_only_a_high_one_has_the_rock() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let everywhere = [0..1440, 0..900];
    let high = see(&gpu, &mut fresh(&gpu, 10), VIEW);
    let low = see(&gpu, &mut fresh(&gpu, 5), VIEW);

    // The rock comes long after the first picture.
    let mut late = bare_board(&gpu, &land_with(10), inland());
    let before = see(&gpu, &mut late, VIEW);
    gpu.install(&mut late, &[CLIFF.into()]);
    assert!(!late.turn_range(), "it shows");
    let after = see(&gpu, &mut late, VIEW);
    assert_eq!(apart(&before, &after, everywhere.clone()), 0);
    see(&gpu, &mut late, AWAY);
    assert!(late.turn_range() && !late.turn_range());
    let turned = see(&gpu, &mut late, VIEW);
    assert_eq!(apart(&turned, &high, everywhere.clone()), 0);
    assert!(apart(&before, &turned, [0..800, 150..520]) > 50_000);
    // Neither the low range takes its rock, nor the Hill right beside the high one. On this part of the Hill's own ledge, south of
    // where the mountain's ridge and shadow reach it, the paint still asks the mountain's hex what stone is here (`grounds_at`).
    assert_eq!(apart(&before, &turned, [1100..1440, 680..900]), 0);
    let [x, y] = middle(4 * SIZE[0] + 6);
    let pixel = |v: f32, view: f32, half: f32| ((v - view) * 2.5 + half) as u32;
    let ledge = [
        pixel(x - 14., 330., 720.)..pixel(x - 1., 330., 720.),
        pixel(y + 10., 240., 450.)..pixel(y + 28., 240., 450.),
    ];
    let most = (before.enumerate_pixels().zip(turned.pixels()))
        .filter(|((x, y, _), _)| ledge[0].contains(x) && ledge[1].contains(y))
        .flat_map(|((.., a), b)| (0..3).map(|k| a[k].abs_diff(b[k])))
        .max();
    assert!(most <= Some(2), "the Hill's ledge changed by {most:?}");

    // A turn taken back hides half of it. At once it looks as if the seat had never known more.
    late.update(&gpu.device, &land_with(5)).unwrap();
    late.look_away();
    assert_eq!(apart(&see(&gpu, &mut late, VIEW), &low, everywhere), 0);
}

#[test]
fn a_hill_far_from_mountains_keeps_its_stone_when_the_pack_arrives() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(LONE_HILL);
    let view = [x, y, 4.8, 50., 0.];
    let mut bare = lone_hill_bare(&gpu, "Desert");
    let before = see(&gpu, &mut bare, view);
    gpu.install(&mut bare, &[CLIFF.into()]);
    assert_eq!(
        apart(&before, &see(&gpu, &mut bare, view), [0..1440, 0..900]),
        0
    );
    // A second board starts with no cached pages. The comparison must also
    // hold when the whole face is painted with the pack already present.
    let mut fresh = lone_hill_bare(&gpu, "Desert");
    gpu.install(&mut fresh, &[CLIFF.into()]);
    assert_eq!(
        apart(&before, &see(&gpu, &mut fresh, view), [0..1440, 0..900]),
        0
    );
}

#[test]
fn only_dry_hills_show_the_scanned_stone() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let [x, y] = middle(LONE_HILL);
    let view = [x, y, 4.8, 50., 0.];
    let changed = ["Desert", "Plains", "Grassland", "Tundra"].map(|land| {
        let mut board = lone_hill_bare(&gpu, land);
        let before = see(&gpu, &mut board, view);
        board.flatten_hill_stone(&gpu.queue);
        let after = see(&gpu, &mut board, view);
        apart(&before, &after, [480..960, 210..690])
    });
    let [sand, plains, grass, snow] = changed;
    assert!(
        sand > 100 && plains > 100 && grass == 0 && snow == 0,
        "{changed:?}"
    );
}
