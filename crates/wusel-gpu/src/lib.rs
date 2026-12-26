//! Drawing shared by the views of all games: GPU set-up, a sprite atlas with
//! an instanced batch, text, the camera, scaling the finished picture, and
//! rendering into a PNG without a window. Knows nothing about any game.

pub mod ahead;
pub mod among;
pub mod camera;
pub mod fine;
pub mod gpu;
pub mod letters;
pub mod layout;
pub mod kept;
pub mod sharpen;
pub mod parts;
pub mod pointer;
pub mod rows;
pub mod shot;
pub mod sprite;
pub mod text;
pub mod upscale;

pub use among::{Other, WorldView};
pub use camera::{Camera, farthest};
pub use gpu::Gpu;
