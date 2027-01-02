// SPDX-License-Identifier: GPL-3.0-or-later
//! Draws what stands on a desk, for the programs that make pictures of the menus.

use crate::desk::{self, Desk};
use std::{error::Error, path::Path};
use wusel_gpu::{gpu::Gpu, shot::pixels};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_ui::{draw::{List, Pic}, node::id, render::Renderer, skin::Skin};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

pub struct Studio {
    gpu: Gpu,
    r: Renderer,
}

impl Studio {
    pub fn new() -> Result<Studio, Box<dyn Error>> {
        let gpu = Gpu::new(None, Gpu::instance(None))?;
        let r = Renderer::new(&gpu.device, FORMAT);
        Ok(Studio { gpu, r })
    }

    /// For another game. (A renderer keeps the letters it has drawn, and each game has others under the
    /// same number.)
    pub fn clear(&mut self) {
        self.r = Renderer::new(&self.gpu.device, FORMAT);
    }

    pub fn give(&mut self, pic: Pic, i: &Image) {
        self.r.set(&self.gpu.device, &self.gpu.queue, pic, i.w, i.h, &i.rgba);
    }

    /// The pictures of a look; some have words on them.
    pub fn dress(&mut self, game: GameId, folder: &Path, language: &str) -> Vec<(String, Image)> {
        let all = desk::look(game, folder, language).pictures();
        all.iter().for_each(|(name, i)| self.give(id(name), i));
        all
    }

    /// What is to be seen now, red, green, blue and alpha of each pixel.
    pub fn shoot(&mut self, d: &mut Desk) -> Result<Image, Box<dyn Error>> {
        for pic in std::mem::take(&mut d.wanted) {
            if let Some(i) = desk::picture(d, pic) {
                self.give(pic, &i);
            }
        }
        for (pic, i) in d.ui.take_pictures() {
            self.give(pic, &i);
        }
        let mut list = List::default();
        let mut page = d.ui.paint(d.now).list.clone();
        d.skin.alive(&mut page, d.now, false);
        list.append(&page);
        let screen = d.ui.screen();
        let (w, h) = (screen.w as u32, screen.h as u32);
        self.r.prepare(&self.gpu.device, &self.gpu.queue, (w, h), &list, d.ui.fonts());
        let rgba = pixels(&self.gpu, FORMAT, (w, h), |view, _, _| self.draw(view))?;
        Ok(Image { w, h, rgba })
    }

    fn draw(&self, view: &wgpu::TextureView) {
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("pages"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        self.r.draw(&mut pass);
        drop(pass);
        self.gpu.queue.submit([enc.finish()]);
    }
}
