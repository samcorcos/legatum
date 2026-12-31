//! Shaders used ahead of the first frame that needs them (`board/warm.rs`).
use super::*;

/// Packs that come before the first frame have their shaders used early, and those that come after it don't. Both look the same.
#[test]
fn a_board_whose_models_came_before_its_first_frame_looks_like_one_whose_models_came_after() {
    let Some(gpu) = gpu() else {
        return eprintln!("skipped: no graphics here");
    };
    let count = (SIZE[0] * SIZE[1]) as usize;
    // It looks for the edge of the known land.
    let known: Vec<bool> = (0..count).map(|i| i > 0).collect();
    let (size, _) = shores(&known, 4., [0; 4]);
    let inland = [255, 0, 90, 58].repeat((size[0] * size[1]) as usize);
    let tiles = vec![("Forest", true, 0); count];
    let packet = serde_json::json!({"format": FORMAT, "seat": 0, "size": SIZE, "tiles": tiles, "wonders": []});
    for low in [false, true] {
        let [before, after] = [false, true].map(|late| {
            let mut board = Board::with_quality(&gpu.device, TextureFormat::Rgba8Unorm, low);
            board.warm(&gpu.device, &gpu.queue);
            let mut board = lay(&gpu, board, &packet.to_string(), (size, inland.clone()));
            board
                .set_view(middle(4 * SIZE[0] + 4), 1.4, 50., 0., [360., 225.])
                .unwrap();
            let bare = late.then(|| gpu.picture(&mut board, [720, 450]));
            // Trees stand still, and a scout bends.
            gpu.packs(&mut board);
            gpu.install(&mut board, &["unit-scout".into()]);
            let whole = gpu.picture(&mut board, [720, 450]);
            assert!(bare.is_none_or(|bare| bare != whole), "no tree stands");
            whole
        });
        assert!(before == after, "low = {low}");
    }
}
