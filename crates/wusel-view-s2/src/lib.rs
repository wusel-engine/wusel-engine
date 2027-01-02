// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws a match of The Settlers II: land, roads, buildings, people, animals,
//! ships, fog, building help, the small map; and tells what is under the
//! pointer. The rules are not in here. Whoever has them fills a
//! [`scene::Scene`] with plain values, the view draws it.
//!
//! ```no_run
//! use wusel_formats_s2::content::Nation;
//! use wusel_formats_s2::terrain::Landscape;
//! use wusel_gpu::{Camera, Gpu};
//! use wusel_view_s2::look::{BuildingInfo, Looks};
//! use wusel_view_s2::s2look::S2Look;
//! use wusel_view_s2::scene::{Land, Scene, Thing, What};
//! use wusel_view_s2::view::{View, pick_node};
//!
//! # fn example(
//! #     game: &std::path::Path,
//! #     gpu: &Gpu,
//! #     format: wgpu::TextureFormat,
//! #     target: &wgpu::TextureView,
//! # ) -> anyhow::Result<()> {
//! let look = S2Look::open(game, Landscape::Greenland)?;
//! let players = vec![look.player(Nation::Romans, 0)]; // the game's blue
//! let mut view = View::new(gpu, format, Looks::new(vec![Box::new(look)]))?;
//!
//! let mut land = Land::new(Landscape::Greenland, 64, 64, 8); // all meadow
//! let hill = land.index(10, 11);
//! land.heights[hill] = 14;
//! land.shade_around(10, 11);
//! let house = BuildingInfo::new(wusel_formats_s2::content::Building::Farm, Nation::Romans);
//! let things = vec![Thing { x: 10, y: 10, player: 0, number: 0, what: What::Building(house) }];
//! let scene = Scene { things, ..Scene::new(land, players) };
//!
//! let camera = Camera { center: scene.land.place(10, 10), zoom: 1.0 };
//! let size = (1920, 1080);
//! view.draw(gpu, target, size, &scene, &camera);
//! let thing = view.pick([960.0, 520.0]).map(|n| scene.things[n]);
//! let node = pick_node(&scene.land, &camera, size, [960.0, 520.0]);
//! # Ok(())
//! # }
//! ```
//!
//! # Parts
//!
//! | Module | What |
//! |---|---|
//! | [`scene`] | The input: land, things on nodes, shots, marks, time |
//! | [`view`] | Draws a scene and picks; [`view::View::prepare`] and [`view::View::paint`] fit into a render pass of the caller |
//! | [`look`] | What things look like: the interface to the pictures of any game |
//! | [`s2look`] | The pictures of The Settlers II |
//! | [`minimap`] | The small map as a picture |
//! | [`demo`] | A settlement with everything in it, for tests and pictures |
//!
//! # From a simulation to a scene
//!
//! - Nodes, heights, terrains, roads and directions are numbered as in the map
//!   files. Everything goes on beyond the edges of the map; the camera may be
//!   anywhere.
//! - [`scene::Land`] stays for the whole match. Change it as you like: the view
//!   finds changed rows by itself. After a new height call
//!   [`scene::Land::shade_around`], after new owners [`scene::Land::set_stones`].
//! - The things can be made anew for every frame, in any order. The view sorts
//!   them by rows and draws people between two rows after the upper one.
//! - Someone who walks stands on the node that they left, with
//!   [`scene::Way::ToNext`] and the part of the way they have gone, or
//!   [`scene::Way::FromDoor`] at a house. For smooth movement calculate that
//!   part for the time of the picture, not for the last step of the rules.
//! - [`scene::Fog::Seen`] shows the land darker and hides who moves. Which
//!   houses and trees are *remembered* there is up to the caller: the view
//!   draws the things it gets.
//! - [`scene::Scene::time`] drives trees, flags, water and smoke only. Work,
//!   growth and fire follow the rules, with a [`look::Progress`].
//!
//! # Measured in a picture of the original
//!
//! A screenshot of the Gold Edition in 640x480 with all its 256 colours was
//! compared pixel by pixel. All its colours are in `PAL5.BBM`, which is not the
//! palette in the texture file. Houses, flags, roads to the door and border
//! stones lie on the same pixels. Where nothing covers them, 98 of 100 pixels of
//! the roads and 86 to 92 of 100 of level ground have the very same colour; the
//! others are a neighbour in the texture. Not to be seen in that picture: seams
//! between terrains, water, fog, winter and wasteland.
//!
//! # Differences
//!
//! | What | The Settlers II | Return to the Roots | Here |
//! |---|---|---|---|
//! | Colours of the pictures | the landscape's palette | always Greenland's | as the original |
//! | Light on slopes | table for 128 brightnesses and 256 colours | multiplied | the table; multiplied if the files lack it |
//! | Light of water and lava | not known for slopes | multiplied | always neutral, for the table would stop the waves |
//! | Roads | texture's columns 3 to 45, turned by its long axis | all 64 columns | as the original |
//! | Textures of land | 30.4 of the 48 columns, from 1.3 | 31, from 0.5 | as the original |
//! | Waves | only the moving colours of the water | the same | the same |
//! | Player colours | eight, each with four shades | one colour, four brightnesses | both, see [`scene::Player`] |
//! | Pig breeder going back | walks to the door | wrong direction | to the door |
//! | Animals with six pictures per step | not compared | jump a little | walk evenly |
//! | Border flags | far, middle, near | a fourth for attacks from the sea | the fourth looks like near |
//! | Fog over goods, people, fire | hidden | hidden | hidden |
//! | Larger and smaller picture | none | yes | yes, with sharp or smooth pixels ([`view::View::smooth`]) |
//! | Half transparent smoke | not compared | mixed on stored values | a little brighter on an sRGB target |

pub mod demo;
mod ground;
pub mod look;
mod masked;
pub mod minimap;
pub mod s2look;
pub mod scene;
mod sprites;
pub mod view;

pub use ground::save_memory;
