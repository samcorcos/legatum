//! The browser's 3D board and the native tools that draw a player's map with wgpu.
//! Floats live here, never in the engine. Nothing drawn feeds back into the game.

#[cfg(feature = "landscape")]
pub mod board;
pub mod camera;
pub mod chunks;
pub mod files;
pub mod forest;
pub mod geom;
pub mod gpu;
pub mod headless;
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
pub use gpu::MapRenderer;
pub use headless::Headless;
pub use overlay::{Marks, Overlay};
pub use pieces::Pieces;
pub use scene::{Mesh, Vertex, build, build_with};
#[cfg(feature = "landscape")]
pub use view::View;
