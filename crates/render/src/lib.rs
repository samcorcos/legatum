//! Legatum's map renderer. It draws one player's view of the map ([`legatum_core::view::PlayerView`])
//! with the GPU through wgpu, so the same Rust code draws the map natively on iPhone (Metal) and,
//! later, in the browser (WebGPU or WebGL2) and the desktop app. Floats live here, never in the
//! engine: nothing drawn feeds back into the game.

#[cfg(feature = "landscape")]
pub mod board;
pub mod camera;
pub mod chunks;
pub mod effects;
pub mod files;
pub mod forest;
pub mod geom;
pub mod gpu;
pub mod headless;
#[cfg(feature = "landscape")]
pub mod landscape;
pub mod minimap;
pub mod noise;
pub mod overlay;
pub mod palette;
pub mod pieces;
pub mod relief;
pub mod scene;
pub mod terrain;
#[cfg(feature = "landscape")]
pub mod view;
pub mod work;
pub mod yields;

#[cfg(feature = "landscape")]
pub use board::Board;
pub use camera::Camera;
pub use chunks::Chunks;
pub use effects::Effects;
pub use gpu::MapRenderer;
pub use headless::Headless;
#[cfg(feature = "landscape")]
pub use landscape::Landscape;
pub use overlay::{Marks, Overlay};
pub use pieces::Pieces;
pub use scene::{Mesh, Vertex, build, build_with};
#[cfg(feature = "landscape")]
pub use view::View;

/// Whether this build holds the optional 3D map (the `landscape` feature).
pub const LANDSCAPE: bool = cfg!(feature = "landscape");
