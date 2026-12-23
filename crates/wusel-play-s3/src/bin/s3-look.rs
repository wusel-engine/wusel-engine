// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws everything there is of a kind as a tribe of Settlers IV shows it, into a PNG.
//!
//! ```text
//! s3-look OUT.png GALLERY PEOPLE TRIBE [ZOOM] [WIDTHxHEIGHT] [X,Y] [TIME]
//! s3-look out/x.png buildings amazon viking 1 2000x1400
//! ```
//!
//! GALLERY: buildings, construction, settlers, work, goods, nature, ships, marks, machines.
//! TRIBE: roman, viking, mayan, trojan, or own for the pictures of Settlers III. X,Y is the
//! point in the middle. The folders come from `WUSEL_DATA_S3` and `WUSEL_DATA`.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use wusel_gpu::Gpu;
use wusel_looks::equals::Tribe;
use wusel_looks::s4_for_s3::{S4Look, Source};
use wusel_play_s3::table::ways;
use wusel_view_s3::look::{Group, Looks, lent};
use wusel_view_s3::s3look::S3Look;
use wusel_view_s3::{View, gallery, look_at};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

fn pair<T: std::str::FromStr>(text: &str, by: char) -> Option<(T, T)> {
    let (a, b) = text.split_once(by)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn folder(variable: &str) -> Result<PathBuf> {
    let all = std::env::var_os(variable).with_context(|| format!("{variable} is missing"))?;
    std::env::split_paths(&all).next().context("no folder")
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, what, people, tribe, more @ ..] = args.as_slice() else {
        bail!("s3-look OUT.png GALLERY PEOPLE TRIBE [ZOOM] [WIDTHxHEIGHT] [X,Y] [TIME]");
    };
    let tribe = match tribe.as_str() {
        "roman" => Some(Tribe::Roman),
        "viking" => Some(Tribe::Viking),
        "mayan" => Some(Tribe::Mayan),
        "trojan" => Some(Tribe::Trojan),
        "own" => None,
        other => bail!("no such tribe: {other}"),
    };
    let zoom = more.first().map_or(Ok(1.0), |z| z.parse())?;
    let size = more.get(1).map_or(Some((1600, 1000)), |s| pair(s, 'x')).context("WIDTHxHEIGHT")?;
    let (mut scene, middle) = gallery::scene(what, people)?;
    let (x, y) = more.get(2).map_or(Some(middle), |s| pair(s, ',')).context("X,Y")?;
    scene.time = more.get(3).map_or(Ok(0), |t| t.parse())?;
    let data3 = folder("WUSEL_DATA_S3")?;
    let mut looks = Looks::new(vec![Box::new(S3Look::open(&data3)?)]);
    if let Some(tribe) = tribe {
        let source = Source::open(&folder("WUSEL_DATA")?, Arc::new(S3Look::open(&data3)?), ways)?;
        let number = looks.add(Box::new(S4Look::new(source, tribe)));
        scene.players.iter_mut().for_each(|p| p.looks = lent(number as u8));
        looks.prefer(Group::Nature, number);
        if what == "nature" {
            looks.prefer(Group::Ground, number);
        }
    }
    let gpu = Gpu::new(None, Gpu::instance(None))?;
    let mut view = View::new(&gpu.device, &gpu.queue, FORMAT, looks)?;
    view.prepare(&gpu.device, &gpu.queue, &scene, look_at(&scene, x, y, zoom), size);
    wusel_gpu::shot::render_to_png(&gpu, FORMAT, size, Path::new(out), |target, _, _| {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let attachment = wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("view"),
            color_attachments: &[Some(attachment)],
            ..Default::default()
        });
        view.draw(&mut pass);
        drop(pass);
        gpu.queue.submit([encoder.finish()]);
    })?;
    println!("{out}");
    Ok(())
}
