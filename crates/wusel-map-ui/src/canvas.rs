// SPDX-License-Identifier: GPL-3.0-or-later

//! What draws the land under the editor. The editor itself knows nothing about graphics of a
//! game: it asks a [`Canvas`] for the measures of the ground, tells it what has changed, and
//! lets it draw. Pointer, brush, marks, layers and the camera are the editor's business and
//! work the same way over every canvas.
//!
//! # Writing one
//!
//! * [`Canvas::measure`]: how far points are apart at zoom 1. The place of the point (x, y) on
//!   the screen has to be the one [`Measure::flat`] and [`Eye::to_screen`](crate::eye::Eye)
//!   give, moved up by its height times [`Measure::lift`]. Then the pointer meets what is seen.
//! * [`Canvas::show`]: called before drawing whenever something has changed, with the whole map
//!   after the change. `changed.whole` is true the first time and after every change of the
//!   size; otherwise `changed.cells` are the points with other values and `changed.layers` says
//!   of which kind. `changed.things`: buildings, settlers, goods. `changed.info`: players.
//!   Painting on a large map calls this in every frame, so take over only those points.
//! * [`Canvas::draw`]: everything on the land into the target, which is cleared here first. A
//!   map without an edge is repeated as far as one can see.
//! * [`Canvas::picture`], if it is easy: small pictures for the lists.

pub mod cloth;
pub mod dots;
pub mod plain;
pub mod s2;
pub mod s3;
mod small;
pub mod wl;

use crate::eye::{Eye, Measure};
use std::{ops::RangeInclusive, path::Path};
use wusel_gpu::Gpu;
use wusel_input::draw::Image;
use wusel_map::{
    doc::{Document, Game},
    edit::Changed,
};

/// What is drawn now.
pub struct Moment<'a> {
    pub doc: &'a Document,
    pub eye: Eye,
    /// Seconds, for water and whatever else moves.
    pub time: f64,
}

pub trait Canvas {
    fn measure(&self) -> Measure;

    /// How near and how far the land can be looked at.
    fn zoom(&self) -> RangeInclusive<f32> {
        0.125..=4.0
    }

    fn show(&mut self, doc: &Document, changed: &Changed);

    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, now: &Moment);

    /// Whether pictures the last [`Canvas::draw`] wanted are still being read: they are there in
    /// one of the next.
    fn is_waiting(&self) -> bool {
        false
    }

    /// Whether [`Canvas::picture`] knows buildings, settlers and goods.
    fn has_pictures(&self) -> bool {
        false
    }

    /// A picture of an object, building or anything else with a name such as `s2:tree_1.0`, for
    /// lists. Without one the editor draws a simple sign.
    fn picture(&mut self, _name: &str) -> Option<Image> {
        None
    }
}

/// The canvas for a map: with the pictures of its game if `root` has them, else a plain one.
/// The folder is the one of the game's installation, for Settlers II with `DATA` and `GFX`,
/// for Settlers III with `GFX` in it, for Widelands with `world` and `tribes`. Whoever has read
/// the files of Widelands already makes a [`wl::Wl`] of them, which is much faster.
pub fn open(format: wgpu::TextureFormat, doc: &Document, root: Option<&Path>) -> Box<dyn Canvas> {
    let made = root.and_then(|root| {
        let made: anyhow::Result<Box<dyn Canvas>> = match doc.ground() {
            Game::S2 => s2::S2::open(format, root, doc).map(|c| Box::new(c) as _),
            Game::S3 => s3::S3::open(format, root).map(|c| Box::new(c) as _),
            Game::S1 => s2::S2::first(format, root).map(|c| Box::new(c) as _),
            Game::Widelands => wl::Wl::open(format, root).map(|c| Box::new(c) as _),
            Game::S4 => return None,
        };
        made.inspect_err(|e| log::warn!("no pictures for the map from {}: {e:#}", root.display())).ok()
    });
    made.unwrap_or_else(|| Box::new(plain::Plain::new(format)))
}

/// A pass that draws over what is there, or clears it first.
pub(crate) fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, target: &wgpu::TextureView, clear: bool) -> wgpu::RenderPass<'e> {
    pass_on(encoder, target, clear.then_some(wgpu::Color::BLACK))
}

/// A pass on an even ground of this colour, or over what is there.
pub(crate) fn pass_on<'e>(encoder: &'e mut wgpu::CommandEncoder, target: &wgpu::TextureView, ground: Option<wgpu::Color>) -> wgpu::RenderPass<'e> {
    let load = ground.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear);
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("map editor"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
            depth_slice: None,
        })],
        ..Default::default()
    })
}
