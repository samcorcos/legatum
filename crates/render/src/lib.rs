//! Legatum's map renderer. It draws one player's view of the map ([`legatum_core::view::PlayerView`])
//! with the GPU through wgpu, so the same Rust code draws the map natively on iPhone (Metal) and,
//! later, in the browser (WebGPU or WebGL2) and the desktop app. Floats live here, never in the
//! engine: nothing drawn feeds back into the game.

pub mod camera;
pub mod geom;
pub mod gpu;
pub mod headless;
pub mod palette;
pub mod scene;

pub use camera::Camera;
pub use gpu::MapRenderer;
pub use headless::Headless;
pub use scene::{Mesh, Vertex, build};
