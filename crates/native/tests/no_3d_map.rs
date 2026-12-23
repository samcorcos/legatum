//! The iPhone app draws the painted map. The website's optional 3D map must not come with it.

#[test]
fn the_app_is_built_without_the_3d_map() {
    const { assert!(!legatum_render::LANDSCAPE) }
}
