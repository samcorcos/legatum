//! The 3D board. Nothing drawn feeds back into the game.

#[cfg(feature = "landscape")]
pub mod board;
pub mod forest;
pub mod geom;
#[cfg(feature = "landscape")]
mod gpu;
pub mod noise;
#[cfg(any(feature = "landscape", test))]
mod terrain;
#[cfg(feature = "landscape")]
pub mod view;

#[cfg(feature = "landscape")]
pub use board::Board;
#[cfg(feature = "landscape")]
pub use view::View;
