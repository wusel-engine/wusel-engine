// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Pictures: PNG files, sprite sheets and animations of single files.
//!
//! An animation called `walk_e` in the folder `f` has, for each scale, either
//! one sprite sheet `f/walk_e_1.png` or numbered files `f/walk_e_1_00.png`,
//! `f/walk_e_1_01.png` …. The scales are `_0.5`, `_1`, `_2` and `_4`; scale 1
//! always exists, and its `_1` may be left out. A file with `_pc` before the
//! extension is the player's colour mask for the file without it.

use crate::files::Files;
use crate::model::{Animation, Frames};
use crate::{Error, Result};

/// Bytes of one decoded picture.
const MAX_BYTES: usize = 128 << 20;

/// Pixels per point of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scale {
    Half,
    One,
    Two,
    Four,
}

impl Scale {
    pub const ALL: [Scale; 4] = [Scale::Half, Scale::One, Scale::Two, Scale::Four];

    pub fn factor(self) -> f32 {
        match self {
            Scale::Half => 0.5,
            Scale::One => 1.0,
            Scale::Two => 2.0,
            Scale::Four => 4.0,
        }
    }

    /// The smallest of `available` that is at least as fine as `wanted`, else
    /// the finest. `available` must be sorted.
    pub fn best(available: &[Scale], wanted: f32) -> Option<Scale> {
        let fine = available.iter().find(|s| s.factor() >= wanted);
        fine.or(available.last()).copied()
    }

    /// In file names.
    fn suffixes(self) -> &'static [&'static str] {
        match self {
            Scale::Half => &["_0.5"],
            Scale::One => &["_1", ""],
            Scale::Two => &["_2"],
            Scale::Four => &["_4"],
        }
    }
}

/// Four bytes for each pixel: red, green, blue, opacity (not multiplied).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// All frames of an animation in one scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprites {
    pub scale: Scale,
    /// The size of every frame, in pixels.
    pub width: u32,
    pub height: u32,
    /// The pixel that lies on the object's position, in this scale.
    pub hotspot: (f32, f32),
    pub frames: Vec<Picture>,
    /// How much of a pixel takes the player's colour, one byte for each
    /// pixel; as many as frames, or none.
    pub masks: Vec<Vec<u8>>,
}

impl Picture {
    /// Reads a PNG file of any colour type.
    pub fn decode(bytes: &[u8]) -> std::result::Result<Picture, String> {
        let limits = png::Limits { bytes: MAX_BYTES };
        let mut decoder = png::Decoder::new_with_limits(bytes, limits);
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let (width, height) = reader.info().size();
        let pixels = u64::from(width) * u64::from(height);
        if pixels * 4 > MAX_BYTES as u64 {
            return Err(format!("{width}x{height} pixels are too many"));
        }
        let mut raw = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut raw).map_err(|e| e.to_string())?;
        raw.truncate(info.buffer_size());
        // (whole pixels, not byte by byte: a tribe has thousands of pictures)
        let turn = |size: usize, pixel: fn(&[u8]) -> [u8; 4]| {
            let mut rgba = vec![0; raw.len() / size * 4];
            for (to, from) in rgba.chunks_exact_mut(4).zip(raw.chunks_exact(size)) {
                to.copy_from_slice(&pixel(from));
            }
            rgba
        };
        let rgba = match info.color_type {
            png::ColorType::Rgb => turn(3, |p| [p[0], p[1], p[2], 255]),
            png::ColorType::Grayscale => turn(1, |p| [p[0], p[0], p[0], 255]),
            png::ColorType::GrayscaleAlpha => turn(2, |p| [p[0], p[0], p[0], p[1]]),
            png::ColorType::Rgba => raw,
            // Turned into colours above.
            png::ColorType::Indexed => return Err("colours are missing".into()),
        };
        match rgba.len() as u64 == pixels * 4 {
            true => Ok(Picture {
                width,
                height,
                rgba,
            }),
            false => Err("pixels are missing".into()),
        }
    }

    pub fn read(files: &Files, path: &str) -> Result<Picture> {
        let picture = Picture::decode(&files.read(path)?);
        picture.map_err(|e| Error::Invalid(format!("{path}: {e}")))
    }

    /// A part; it must lie within the picture.
    fn cut(&self, x: u32, y: u32, width: u32, height: u32) -> Picture {
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in y..y + height {
            let start = (row as usize * self.width as usize + x as usize) * 4;
            rgba.extend_from_slice(&self.rgba[start..start + width as usize * 4]);
        }
        Picture {
            width,
            height,
            rgba,
        }
    }

    fn mask(&self) -> Vec<u8> {
        let weight = |p: &[u8]| (u32::from(p[0]) * u32::from(p[3]) / 255) as u8;
        self.rgba.chunks_exact(4).map(weight).collect()
    }
}

impl Sprites {
    /// A frame for a player: a coloured pixel keeps its brightness.
    pub fn colored(&self, frame: usize, color: [u8; 3]) -> Option<Picture> {
        let mut picture = self.frames.get(frame)?.clone();
        let Some(mask) = self.masks.get(frame) else {
            return Some(picture);
        };
        for (pixel, &weight) in picture.rgba.chunks_exact_mut(4).zip(mask) {
            let part = |i: usize| f32::from(pixel[i]) / 255.0;
            let brightness = 0.299 * part(0) + 0.587 * part(1) + 0.114 * part(2);
            let weight = f32::from(weight) / 255.0;
            for (value, color) in pixel.iter_mut().zip(color) {
                let mixed =
                    f32::from(*value) * (1.0 - weight) + f32::from(color) * brightness * weight;
                *value = mixed.round() as u8;
            }
        }
        Some(picture)
    }
}

/// The files of an animation in one scale; empty if it does not have it.
pub fn pictures(files: &Files, animation: &Animation, scale: Scale) -> Vec<String> {
    for suffix in scale.suffixes() {
        let base = format!("{}{suffix}", animation.file);
        // The first kind of number that exists is taken.
        let numbers: &[&str] = match animation.frames {
            Frames::Files => &["", "_?", "_??", "_???"],
            Frames::Sheet { .. } => &[""],
        };
        for number in numbers {
            let found = files.numbered(&format!("{base}{number}.png"));
            if !found.is_empty() {
                return found;
            }
        }
    }
    Vec::new()
}

/// The scales of an animation, coarse to fine.
pub fn scales(files: &Files, animation: &Animation) -> Vec<Scale> {
    let mut all = Scale::ALL.to_vec();
    all.retain(|&scale| !pictures(files, animation, scale).is_empty());
    all
}

/// Reads all frames of an animation. A missing scale is an error; scale 1
/// should always be there.
pub fn sprites(files: &Files, animation: &Animation, scale: Scale) -> Result<Sprites> {
    let paths = pictures(files, animation, scale);
    let Some(first) = paths.first() else {
        let suffix = scale.suffixes()[0];
        return Err(Error::Missing(format!("{}{suffix}.png", animation.file)));
    };
    let wrong = |what: String| Err(Error::Invalid(format!("{first}: {what}")));
    let mut pictures = Vec::new();
    let mut masks = Vec::new();
    for path in &paths {
        let picture = Picture::read(files, path)?;
        let mask = format!("{}_pc.png", path.strip_suffix(".png").unwrap_or(path));
        if files.exists(&mask) {
            let mask = Picture::read(files, &mask)?;
            if (mask.width, mask.height) != (picture.width, picture.height) {
                return wrong("the mask has another size".into());
            }
            masks.push(mask);
        }
        pictures.push(picture);
    }
    if !masks.is_empty() && masks.len() != pictures.len() {
        return wrong(format!(
            "{} frames, but {} masks",
            pictures.len(),
            masks.len()
        ));
    }
    let (mut width, mut height) = (pictures[0].width, pictures[0].height);
    if let Frames::Sheet {
        frames,
        columns,
        rows,
    } = animation.frames
    {
        if columns == 0 || rows == 0 || width % columns != 0 || height % rows != 0 {
            return wrong(format!("{width}x{height} is not {columns}x{rows} frames"));
        }
        (width, height) = (width / columns, height / rows);
        if u64::from(frames) > u64::from(columns) * u64::from(rows) {
            return wrong(format!("no room for {frames} frames"));
        }
        let cut = |sheet: &Picture| {
            let frame = |i| sheet.cut(i % columns * width, i / columns * height, width, height);
            (0..frames).map(frame).collect::<Vec<_>>()
        };
        masks = masks.iter().flat_map(cut).collect();
        pictures = pictures.iter().flat_map(cut).collect();
    }
    if pictures
        .iter()
        .any(|p| (p.width, p.height) != (width, height))
    {
        return wrong("the frames have different sizes".into());
    }
    let count = pictures.len() as u32;
    if animation.representative_frame >= count {
        return wrong(format!("no frame {}", animation.representative_frame));
    }
    let hotspot = |value: i32| value as f32 * scale.factor();
    Ok(Sprites {
        scale,
        width,
        height,
        hotspot: (hotspot(animation.hotspot.0), hotspot(animation.hotspot.1)),
        frames: pictures,
        masks: masks.iter().map(Picture::mask).collect(),
    })
}
