use super::*;

fn fixture_view() -> PlayerView {
    let fixture =
        include_str!("../../../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let save: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let game = legatum_wasm::Game::from_save_json(save["game"].as_str().unwrap()).unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

#[test]
fn revision_tracks_only_terrain_and_fog_for_one_seat() {
    let mut view = fixture_view();
    let i = view
        .tiles
        .iter()
        .position(|t| t.explored && t.terrain.is_some())
        .unwrap();
    let revision = TerrainRevision::new(&view);
    view.tiles[i].ruin = !view.tiles[i].ruin;
    assert!(revision.matches(&view));
    let changed = |edit: fn(&mut TileView)| {
        let mut next = view.clone();
        edit(&mut next.tiles[i]);
        assert!(!revision.matches(&next));
    };
    changed(|t| t.visible = !t.visible);
    changed(|t| t.explored = false);
    changed(|t| t.terrain = None);
    changed(|t| t.river ^= 1);
    view.width += 1;
    assert!(!revision.matches(&view));
    view.width -= 1;
    view.height += 1;
    assert!(!revision.matches(&view));
    view.height -= 1;
    view.me = PlayerId(view.me.0 ^ 1);
    assert!(!revision.matches(&view));

    view.tiles[i].explored = false;
    let hidden = TerrainRevision::new(&view);
    assert_eq!(hidden.tiles[i], None);
    view.tiles[i].terrain = None;
    view.tiles[i].river ^= 1;
    assert!(hidden.matches(&view));
}

#[test]
fn changing_seat_clears_the_lit_surface() {
    let Some(gpu) = crate::Headless::new() else {
        return;
    };
    let mut view = fixture_view();
    let (d, q) = (&gpu.device, &gpu.queue);
    let format = TextureFormat::Rgba8Unorm;
    let mut surface = Landscape::new(d, format);
    let size = wgpu::Extent3d {
        width: 256,
        height: 160,
        depth_or_array_layers: 1,
    };
    let target = d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let image = target.create_view(&Default::default());
    let pixels = d.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 256 * 160 * 4,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let (col, row) = view
        .cities
        .iter()
        .find(|c| c.owner == view.me)
        .unwrap()
        .pos
        .to_offset();
    let camera = Camera::on_tile(col, row, 1.);
    let draw = |land: &mut Landscape| {
        land.draw(d, q, &image, [256, 160], &camera, 0.);
        let mut encoder = d.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &pixels,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024),
                    rows_per_image: None,
                },
            },
            size,
        );
        q.submit([encoder.finish()]);
        pixels
            .slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.unwrap());
        d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let bytes = pixels.slice(..).get_mapped_range().unwrap().to_vec();
        pixels.unmap();
        bytes
    };
    surface.set_view(d, &view);
    let first = draw(&mut surface);
    assert!(
        first
            .as_chunks::<4>()
            .0
            .iter()
            .any(|p| *p != palette::UNEXPLORED)
    );
    surface.set_view(d, &view);
    assert!(!surface.redraw_shadows);
    assert_eq!(first, draw(&mut surface));
    view.me = PlayerId(view.me.0 ^ 1);
    surface.set_view(d, &view);
    assert!(surface.redraw_shadows);
    for tile in &mut view.tiles {
        tile.explored = false;
        tile.visible = false;
    }
    surface.set_view(d, &view);
    assert!(
        draw(&mut surface)
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == palette::UNEXPLORED)
    );
}
