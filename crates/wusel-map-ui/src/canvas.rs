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

pub mod dots;
pub mod plain;

use crate::eye::{Eye, Measure};
use std::ops::RangeInclusive;
use wusel_gpu::Gpu;
use wusel_input::draw::Image;
use wusel_map::{doc::Document, edit::Changed};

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

/// A pass that draws over what is there, or clears it first.
pub(crate) fn pass<'e>(encoder: &'e mut wgpu::CommandEncoder, target: &wgpu::TextureView, clear: bool) -> wgpu::RenderPass<'e> {
    let load = if clear { wgpu::LoadOp::Clear(wgpu::Color::BLACK) } else { wgpu::LoadOp::Load };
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
