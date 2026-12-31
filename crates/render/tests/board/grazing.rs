//! Standing horses that graze.
use super::*;

/// Horses of every kind that grazes, side by side on level land as at the normal zoom, `density` pixels to a point.
fn herd<'a>(
    gpu: &'a Gpu,
    ids: &'a [u32],
    density: f32,
) -> impl FnMut(f32, &[u32]) -> image::RgbaImage + 'a {
    let tiles = vec![("Plains", true, 0); (SIZE[0] * SIZE[1]) as usize];
    let land = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    let shore = ([400, 280], [248, 0, 0, 0].repeat(400 * 280));
    let mut board = small_board(gpu, &land.to_string(), shore);
    let kinds = [
        ("Horseman", "Rome"),
        ("Cataphract", "Rome"),
        ("Cuirassier", "Rome"),
        ("Cavalry", "Rome"),
        ("Cataphract", "Mongols"),
    ];
    let units = (ids.iter().zip(kinds.iter().cycle())).map(|(id, (kind, people))| {
        serde_json::json!({"id": id, "kind": kind, "faction": people, "color": TEAL})
    });
    let units: Vec<_> = units.collect();
    board
        .update_units(&serde_json::json!([0, units]).to_string())
        .unwrap();
    gpu.packs(&mut board);
    let homes = (0..ids.len() as i32).map(|n| SIZE[0] * (3 + n / 3) + 3 + n % 3);
    let rows: Vec<_> = (homes.zip(0u8..))
        .flat_map(|(home, n)| {
            let [x, y] = middle(home);
            let (n, home) = (f32::from(n), home as f32);
            [
                n, home, x, y, 0., 0., 0., 0., 0., 0., 0., x, y, x, y, 0., 0.,
            ]
        })
        .collect();
    let [x, y] = middle(SIZE[0] * 3 + 4);
    board
        .set_view([x + 30., y + 10.], 1.25, 50., 0., [400., 240.])
        .unwrap();
    move |seconds, called| {
        board.call_units(called);
        assert_eq!(board.pose_units(&rows).len(), ids.len());
        let size = [400., 240.].map(|n| (n * density) as u32);
        gpu.picture_at(&mut board, size, seconds)
    }
}

/// Within a round every horse has its head down for a while, and one that is called doesn't.
#[test]
fn a_standing_horse_grazes_unless_it_is_called() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let ids = [1, 2, 3, 4, 5];
    let [mut free, mut called] = [(); 2].map(|()| herd(&gpu, &ids, 1.));
    let changed = |a: &image::RgbaImage, b: &image::RgbaImage| {
        let off = a.pixels().zip(b.pixels());
        off.filter(|(a, b)| (0..3).any(|k| a[k].abs_diff(b[k]) > 24))
            .count()
    };
    let moments = (1..16).map(|n| 3. * n as f32);
    let most = moments
        .map(|t| changed(&free(t, &[]), &called(t, &ids)))
        .max();
    assert!(most > Some(150), "{most:?}");
    // On a stopped clock nobody grazes.
    assert!(free(0., &[]) == called(0., &ids));
}
