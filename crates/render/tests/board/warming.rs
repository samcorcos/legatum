//! Shaders used ahead of the first frame that needs them (`board/warm.rs`).
use super::*;

/// The first pack that bends comes to a board already in play. Its shaders are used out of sight, and the picture stays as it was.
#[test]
fn a_pack_that_comes_in_play_leaves_the_picture_as_it_was() {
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
    let mut board = small_board(&gpu, &packet.to_string(), (size, inland));
    board
        .set_view(middle(4 * SIZE[0] + 4), 1.4, 50., 0., [360., 225.])
        .unwrap();
    let before = gpu.picture(&mut board, [720, 450]);
    assert_eq!(
        before,
        gpu.picture(&mut board, [720, 450]),
        "it stands still"
    );
    gpu.install(&mut board, &["unit-scout".into()]);
    assert!(before == gpu.picture(&mut board, [720, 450]));
}
