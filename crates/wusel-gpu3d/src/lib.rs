// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a world of ground and models with sun and shadow, from any side. Knows no game and
//! no file: a view gives it [`wusel_model::Model`]s ([`Renderer::load`]), says what stands
//! where ([`Thing`]) and from where it is seen ([`View`]).
//!
//! The world: x to the east, y up, z to the south, right-handed; what one unit is, is the
//! view's choice. Angles in radians: a turn goes clockwise as seen from above, from the
//! north; a tilt is up when it is positive.
//!
//! [`Renderer::prepare`] draws on a picture of its own with its own depth, because no caller
//! has one; [`Renderer::paint`] lays that into the pass of the caller.

pub mod camera;
mod care;
pub mod clock;
pub mod crowd;
pub mod draw;
mod grass;
pub mod land;
pub mod load;
pub mod math;
mod mist;
pub mod moving;
mod noise;
pub mod pace;
mod pages;
pub mod quick;
mod roads;
mod shade;
mod smoke;
mod span;
mod stamps;
mod tiles;
mod tone;
mod wait;

pub use camera::{Eye, Slant, View};
pub use care::Care;
pub use draw::{Count, Drawn, Light, Next, Place, Renderer, Thing, World};
pub use land::Terrain;
pub use load::{Loaded, Maps, Material, Mesh, Texture, Use};
pub use math::{Matrix, Vec3};
pub use moving::{Figure, Mover, Moving, Step};
pub use pace::Pace;
pub use shade::Suns;
pub use smoke::{Cloud, Smoke};
pub use stamps::{Pressed, Stamps, Stood};
pub use wait::Ticket;
