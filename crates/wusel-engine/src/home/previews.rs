// SPDX-License-Identifier: GPL-3.0-or-later

//! The name of a game that is still being tried out, with a ribbon across it that says so.

use super::{fonts, look::Which};
use crate::gpu::Gpu;
use anyhow::Result;
use std::rc::Rc;
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_ui::{
    draw::List,
    geom::Rect,
    node::{Tone, id, label},
    render::Renderer,
    screen::Screen,
    theme::Role,
    ui::{Source, Ui},
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// The ribbon: how long the picture of its words is and how high it is.
const RIBBON: (u32, u32) = (620, 92);

fn draw(gpu: &Gpu, ui: &mut Ui, mut paint: Renderer, size: (u32, u32), mut list: List) -> Result<Image> {
    // (what comes softly is there after some seconds)
    for n in 0..4 {
        ui.paint(f64::from(n) * 2.0);
        paint.take_from(&gpu.device, &gpu.queue, ui);
    }
    let page = ui.paint(10.0).list.clone();
    list.append(&page);
    let rgba = crate::shot::pixels(gpu, FORMAT, size, |view, _, _| {
        paint.prepare(&gpu.device, &gpu.queue, size, &list, ui.fonts());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("a ribbon"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        paint.draw(&mut pass);
        drop(pass);
        gpu.queue.submit([enc.finish()]);
    })?;
    Ok(Image { w: size.0, h: size.1, rgba })
}

/// "Experimental" in the letters of our menus, dark on yellow.
fn words(gpu: &Gpu) -> Result<Image> {
    let skin = Which::of_game(GameId::S4).skin();
    let screen = Screen::new(RIBBON.0 as f32, RIBBON.1 as f32);
    // (on so small a screen everything is small)
    let large = 1.0 / screen.unit();
    let mut ui = Ui::with_pictures(skin, Vec::new(), fonts(), screen);
    let word = tr!("page-experimental");
    let mut letters = word.chars();
    let word: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
    let node = move |_: &_, _: &_| label(&word).role(Role::Title).times(large).tone(Tone::Is([0x2a, 0x12, 0x06, 0xff])).lines(1).centered().wide();
    ui.open_as(id("ribbon"), "ribbon", Source::Made(Rc::new(node)));
    let mut below = List::default();
    below.fill(Rect::new(0.0, 0.0, RIBBON.0 as f32, RIBBON.1 as f32), 0.0, [0xee, 0xb4, 0x30, 0xff]);
    draw(gpu, &mut ui, Renderer::new(&gpu.device, FORMAT), RIBBON, below)
}

/// Where a ribbon lies on a picture: its middle in pixels, how steeply it rises (sine and cosine), and how large it is.
struct Lies {
    at: (f32, f32),
    rises: (f32, f32),
    k: f32,
}

/// The name of a game that is still being tried out, with the ribbon slanting below it.
pub(super) fn on_trial(gpu: &Gpu, name: &Image) -> Image {
    match words(gpu) {
        Ok(words) => with_ribbon(name, &words),
        Err(e) => {
            log::warn!("no ribbon: {e:#}");
            name.clone()
        }
    }
}

/// The room for a name with the ribbon, and how much of its height the name has.
const TRIAL: (u32, u32) = (880, 560);
const ABOVE: f32 = 0.64;

fn with_ribbon(name: &Image, words: &Image) -> Image {
    let (w, h) = TRIAL;
    let mut all = Image { w, h, rgba: vec![0; (w * h * 4) as usize] };
    let k = (w as f32 / name.w as f32).min(h as f32 * ABOVE / name.h as f32);
    let (from_x, from_y) = ((w as f32 - name.w as f32 * k) / 2.0, (h as f32 * ABOVE - name.h as f32 * k) / 2.0);
    for (n, p) in all.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n as u32 % w) as f32 + 0.5 - from_x, (n as u32 / w) as f32 + 0.5 - from_y);
        p.copy_from_slice(&between(name, x / k - 0.5, y / k - 0.5));
    }
    lay(&mut all, words, &Lies { at: (w as f32 / 2.0, h as f32 * 0.82), rises: (0.1045, 0.9945), k: 0.95 });
    all
}

/// The colour between four pixels; outside there is nothing.
fn between(i: &Image, x: f32, y: f32) -> [u8; 4] {
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let mut sum = [0.0; 4];
    for (dx, dy, much) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (px, py) = (x.floor() as i32 + dx, y.floor() as i32 + dy);
        if px < 0 || py < 0 || px >= i.w as i32 || py >= i.h as i32 {
            continue;
        }
        let c = &i.rgba[((py as u32 * i.w + px as u32) * 4) as usize..][..4];
        let a = f32::from(c[3]) * much;
        (0..3).for_each(|n| sum[n] += f32::from(c[n]) * a);
        sum[3] += a;
    }
    let a = sum[3].max(0.001);
    [(sum[0] / a) as u8, (sum[1] / a) as u8, (sum[2] / a) as u8, sum[3].round() as u8]
}

fn lay(on: &mut Image, words: &Image, l: &Lies) {
    let k = l.k;
    let (long, high) = (words.w as f32, words.h as f32);
    let (sin, cos) = l.rises;
    for (n, p) in on.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n as u32 % on.w) as f32 + 0.5 - l.at.0, (n as u32 / on.w) as f32 + 0.5 - l.at.1);
        // along the ribbon and across it, in its own pixels
        let (u, v) = ((x * cos - y * sin) / k + long / 2.0, (x * sin + y * cos) / k + high / 2.0);
        // (over what is there, or over nothing)
        let mut mix = |c: [f32; 3], much: f32| {
            let (much, there) = (much.clamp(0.0, 1.0), f32::from(p[3]) / 255.0);
            let all = much + there * (1.0 - much);
            if all > 0.0 {
                (0..3).for_each(|i| p[i] = (f32::from(p[i]) + (c[i] - f32::from(p[i])) * much / all) as u8);
                p[3] = (all * 255.0).round() as u8;
            }
        };
        let edge = v.min(high - v).min(u.min(long - u));
        if edge < -10.0 {
            continue;
        }
        if edge < 0.0 {
            // its shadow
            mix([0.0; 3], 0.45 * (1.0 + edge / 10.0));
            continue;
        }
        // (a little lighter at its top)
        let light = 1.08 - 0.2 * v / high;
        let at = |u: f32, v: f32| {
            let (u, v) = (u.clamp(0.0, long - 1.0) as usize, v.clamp(0.0, high - 1.0) as usize);
            let c = &words.rgba[(v * words.w as usize + u) * 4..];
            [f32::from(c[0]), f32::from(c[1]), f32::from(c[2])]
        };
        // (between four pixels)
        let (fu, fv) = ((u - 0.5).rem_euclid(1.0), (v - 0.5).rem_euclid(1.0));
        let (a, b, c, d) = (at(u - 0.5, v - 0.5), at(u + 0.5, v - 0.5), at(u - 0.5, v + 0.5), at(u + 0.5, v + 0.5));
        let ink = [0, 1, 2].map(|i| (a[i] * (1.0 - fu) + b[i] * fu) * (1.0 - fv) + (c[i] * (1.0 - fu) + d[i] * fu) * fv);
        mix(ink.map(|c| (c * light).min(255.0)), edge * k);
        if edge < 4.0 {
            mix([42.0, 18.0, 6.0], (4.0 - edge) * k);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name keeps its colours and lies above the ribbon, and around both one sees what is behind.
    #[test]
    fn a_name_has_the_ribbon_below_it() {
        let name = Image { w: 100, h: 20, rgba: [200, 30, 30, 255].repeat(2000) };
        let words = Image { w: RIBBON.0, h: RIBBON.1, rgba: [240, 180, 40, 255].repeat((RIBBON.0 * RIBBON.1) as usize) };
        let all = with_ribbon(&name, &words);
        let at = |x: u32, y: u32| <[u8; 4]>::try_from(&all.rgba[((y * all.w + x) * 4) as usize..][..4]).unwrap();
        assert_eq!((all.w, all.h), TRIAL);
        assert_eq!((at(440, 180), at(5, 5)[3], at(5, 550)[3]), ([200, 30, 30, 255], 0, 0));
        assert!(at(440, 459)[1] > 150 && at(440, 459)[3] == 255);
    }
}
