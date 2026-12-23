use super::*;

fn fixture_view() -> PlayerView {
    let fixture =
        include_str!("../../../wasm/tests/fixtures/saves/p893-zoom-scout-t34.current.legatum");
    let save: serde_json::Value = serde_json::from_str(fixture).unwrap();
    let game = legatum_wasm::Game::from_save_json(save["game"].as_str().unwrap()).unwrap();
    serde_json::from_str(&game.view_json(0).unwrap()).unwrap()
}

#[test]
fn geometry_revision_tracks_exploration_but_ignores_sight_for_one_seat() {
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
    let mut fog = view.clone();
    fog.tiles[i].visible = !fog.tiles[i].visible;
    assert!(revision.matches(&fog));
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
    view.tiles[i].visible = !view.tiles[i].visible;
    view.tiles[i].terrain = None;
    view.tiles[i].river ^= 1;
    assert!(hidden.matches(&view));
}

// Keep the original handles alive. Equality compares the underlying wgpu
// resources, independent of the address of the Geometry container.
fn resources(land: &Landscape) -> (wgpu::Buffer, wgpu::Buffer, wgpu::Texture) {
    let g = land.geometry.as_ref().unwrap();
    (
        g.vertices.clone(),
        g.indices.clone(),
        g.visibility.texture.clone(),
    )
}

fn assert_clear(bytes: &[u8]) {
    assert!(
        bytes
            .as_chunks::<4>()
            .0
            .iter()
            .all(|p| *p == palette::UNEXPLORED)
    );
}

#[test]
fn visibility_reuses_geometry_but_changing_seat_clears_the_lit_surface() {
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
    // A known forest between two live tiles, preceded by an unexplored
    // tile. An incorrect compacted index or missing canopy update shows
    // up when we compare the entire image to a fresh upload below.
    view.width = 5;
    view.height = 3;
    view.tiles.truncate(15);
    for (i, tile) in view.tiles.iter_mut().enumerate() {
        tile.explored = i != 5;
        tile.visible = tile.explored;
        tile.terrain = tile.explored.then_some(if i == 7 {
            Terrain::Forest
        } else {
            Terrain::Grassland
        });
        tile.river = 0;
    }
    let camera = Camera::on_tile(2, 1, 1.);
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
    surface.set_view(d, q, &view);
    let original = resources(&surface);
    let live = draw(&mut surface);
    assert!(!surface.redraw_shadows);
    surface.set_view(d, q, &view);
    assert_eq!(resources(&surface), original);
    assert!(!surface.redraw_shadows);
    assert!(live == draw(&mut surface));

    view.tiles[7].visible = false;
    surface.set_view(d, q, &view);
    assert_eq!(resources(&surface), original);
    assert!(!surface.redraw_shadows);
    let fog = draw(&mut surface);
    // Remembered woodland fades toward parchment. Check the interior
    // loses chroma and both live neighbours stay byte-identical.
    let chroma = |bytes: &[u8]| {
        let mut sum = 0;
        for y in 72..88 {
            for x in 120..136 {
                let i = (y * 256 + x) * 4;
                sum += u32::from(bytes[i + 1].abs_diff(bytes[i + 2]));
            }
        }
        sum
    };
    assert!(chroma(&fog) < chroma(&live));
    for (i, (before, after)) in live
        .as_chunks::<4>()
        .0
        .iter()
        .zip(fog.as_chunks::<4>().0)
        .enumerate()
    {
        if !(88..168).contains(&(i % 256)) {
            assert_eq!(before, after);
        }
    }

    view.tiles[7].visible = true;
    surface.set_view(d, q, &view);
    assert!(!surface.redraw_shadows);
    assert!(live == draw(&mut surface));

    // A pending geometry rebuild must survive a second update before
    // draw. A different seat must also get entirely new buffers even if
    // its explored terrain and sight happen to match.
    view.me = PlayerId(view.me.0 ^ 1);
    surface.set_view(d, q, &view);
    let fresh = resources(&surface);
    assert_ne!(fresh.0, original.0);
    assert_ne!(fresh.1, original.1);
    assert_ne!(fresh.2, original.2);
    view.tiles[7].visible = false;
    surface.set_view(d, q, &view);
    assert_eq!(resources(&surface), fresh);
    assert!(surface.redraw_shadows);
    assert!(fog == draw(&mut surface));

    // Compare the incremental fog pass against a full build that starts
    // in fog. Poisoning unexplored inputs must affect neither path.
    view.me = PlayerId(view.me.0 ^ 1);
    surface.set_view(d, q, &view);
    assert!(surface.redraw_shadows);
    assert!(fog == draw(&mut surface));
    let prior = resources(&surface);
    view.tiles[5].terrain = Some(Terrain::Mountains);
    view.tiles[5].river = 1;
    view.tiles[5].visible = true;
    surface.set_view(d, q, &view);
    assert_eq!(resources(&surface), prior);
    assert_eq!(surface.geometry.as_ref().unwrap().visibility.bytes[5], 0);
    assert!(!surface.redraw_shadows);
    assert!(fog == draw(&mut surface));

    view.tiles[5].explored = true;
    surface.set_view(d, q, &view);
    assert_ne!(resources(&surface).0, prior.0);
    assert!(surface.redraw_shadows);
    let revealed = draw(&mut surface);
    assert!(revealed != fog);
    let before = resources(&surface);
    view.tiles[7].terrain = Some(Terrain::Ocean);
    surface.set_view(d, q, &view);
    assert_ne!(resources(&surface).0, before.0);
    assert!(surface.redraw_shadows);
    assert!(revealed != draw(&mut surface));

    let mut invalid = view.clone();
    invalid.tiles.pop();
    surface.set_view(d, q, &invalid);
    assert!(surface.revision.is_none() && surface.geometry.is_none());
    assert_clear(&draw(&mut surface));
    surface.set_view(d, q, &view);
    assert!(surface.redraw_shadows && surface.geometry.is_some());
    view.me = PlayerId(view.me.0 ^ 1);
    for tile in &mut view.tiles {
        tile.explored = false;
        tile.visible = false;
    }
    surface.set_view(d, q, &view);
    assert!(surface.revision.is_some() && surface.geometry.is_none());
    assert_clear(&draw(&mut surface));

    view.width = 0;
    view.tiles.clear();
    surface.set_view(d, q, &view);
    assert!(surface.revision.is_none() && surface.geometry.is_none());
    assert_clear(&draw(&mut surface));
}
