// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a match of The Settlers III: the land, everything on it, the fog, the
//! marks and the small map. It knows nothing of the rules: whoever runs the
//! match fills a [`SceneData`] for every frame.
//!
//! - [`scene`]: what the view is told, plain data. Numbers and names are those
//!   of JSettlers (points, six directions, actions with a progress of 0 to 1).
//! - [`look`]: where the pictures come from. The drawing code only asks looks,
//!   so another game's graphics can take the place of the original ones, also
//!   for a part of the things; [`s3look::S3Look`] reads the original files.
//! - [`View`]: draws, and finds the point, building or settler at a place on
//!   the screen. Only visible parts are drawn; of the land only what changed is
//!   uploaded again.
//! - [`minimap`]: the small map as a picture.
//! - [`compose`]: a thing as one picture, for menus.
//! - [`from_map`]: a scene from a map file, for the demo `s3-view` and tests.
//! - [`grid`]: points of the map, land pixels, heights.
//!
//! "Land pixels" are pixels of the original at its own size: a point is 16
//! wide, a row 9 high, and every row begins 8 further to the left.
//!
//! ```no_run
//! use wusel_view_s3::{SceneData, View, look::Looks, look_at, s3look::S3Look};
//!
//! # fn example(gpu: &wusel_gpu::Gpu, pass: &mut wgpu::RenderPass<'_>) -> anyhow::Result<()> {
//! let look = S3Look::open("path/to/the/installation".as_ref())?;
//! let format = wgpu::TextureFormat::Bgra8UnormSrgb;
//! let mut view = View::new(&gpu.device, &gpu.queue, format, Looks::new(vec![Box::new(look)]))?;
//!
//! // every frame
//! let scene = SceneData::default(); // filled from the match
//! let camera = look_at(&scene, 100, 120, 1.0);
//! view.prepare(&gpu.device, &gpu.queue, &scene, camera, (1920, 1080));
//! view.draw(pass); // cleared to black before
//! let clicked = view.settler_at([640.0, 360.0]).or_else(|| view.building_at([640.0, 360.0]));
//! # Ok(())
//! # }
//! ```
//!
//! # Compared with the original
//!
//! "Measured" means: in screenshots of the original showing a map that was
//! drawn here from the same place.
//!
//! | What | Here | Original |
//! |---|---|---|
//! | Height | 1 pixel per step of a map file | the same (measured) |
//! | Light on slopes | 5.5 % darker or 3.4 % brighter per pixel of height between the rows above and below | within 5 % (measured); JSettlers' formula fits worse |
//! | Colours | 24 bits | 16 bits, so 1 to 3 % darker |
//! | Glitter on the water | where the water is deep, every patch at its own time | about the same places, the same colours (measured); its rule is not known |
//! | Shadows | half as bright as the ground, drawn before what stands in front | brightness the same (measured) |
//! | Smoke | moved by hand onto the chimneys; JSettlers has only whole points | not compared |
//! | Speed of animations | JSettlers' | not compared |
//! | Fog | fades from point to point as the scene says | looks the same; how fast it changes is up to the scene |
//! | War machines | not drawn, JSettlers has no table for their pictures | catapults, cannons, ballistas, gongs |
//! | Birds | none, JSettlers knows no pictures of any | not known |
//! | Small map | own border white, dark blue water; other players' borders in their colour | the first two the same (measured) |
//! | Zoom | 1/8 to 8, smooth below 1 | not compared |

pub mod compose;
mod enlarged;
pub mod from_map;
pub mod gallery;
pub mod grid;
mod ground;
mod land;
pub mod look;
pub mod minimap;
mod pixels;
pub mod s3look;
pub mod scene;
mod sprites;
mod things;
mod view;

pub use scene::SceneData;
pub use things::{Pin, Pinned, Thing, needs_worker};
pub use view::{Statistics, View, ZOOM, look_at};
