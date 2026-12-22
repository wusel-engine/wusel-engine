//! Plain RGBA pictures: what every decoder here returns.

use crate::{Error, Result};

/// Largest side accepted for any picture; the largest in use is 11264.
pub const MAX_SIDE: u32 = 16384;

/// 8-bit RGBA, rows from top to bottom, alpha not multiplied into the colour.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// A rectangle of whole pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    /// Lies completely inside a picture of this size.
    pub fn inside(&self, width: u32, height: u32) -> bool {
        self.x as u64 + self.w as u64 <= width as u64
            && self.y as u64 + self.h as u64 <= height as u64
    }
}

impl Picture {
    /// A fully transparent picture.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; width as usize * height as usize * 4],
        }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        [
            self.rgba[i],
            self.rgba[i + 1],
            self.rgba[i + 2],
            self.rgba[i + 3],
        ]
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, c: [u8; 4]) {
        let i = (y as usize * self.width as usize + x as usize) * 4;
        self.rgba[i..i + 4].copy_from_slice(&c);
    }

    /// Copy of a part.
    pub fn crop(&self, r: Rect) -> Result<Self> {
        if !r.inside(self.width, self.height) {
            return Err(Error::Invalid("rectangle outside the picture".into()));
        }
        let row = self.width as usize * 4;
        let mut rgba = Vec::with_capacity(r.w as usize * r.h as usize * 4);
        for y in r.y..r.y + r.h {
            let start = y as usize * row + r.x as usize * 4;
            rgba.extend_from_slice(&self.rgba[start..start + r.w as usize * 4]);
        }
        Ok(Self {
            width: r.w,
            height: r.h,
            rgba,
        })
    }

    /// A quarter turn against the clock (undoes the packer's turn).
    pub fn turned_back(&self) -> Self {
        let mut out = Self::new(self.height, self.width);
        for y in 0..self.height {
            for x in 0..self.width {
                out.set_pixel(y, self.width - 1 - x, self.pixel(x, y));
            }
        }
        out
    }

    /// Half the size (rounded up), each pixel the average of four. Colours
    /// count by their alpha, so transparent pixels leave no dark edge.
    pub fn half(&self) -> Self {
        let (w, h) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let row = self.width as usize * 4;
        for y in 0..h as usize {
            let top = &self.rgba[2 * y * row..][..row];
            let below = (2 * y + 1).min(self.height as usize - 1);
            let bottom = &self.rgba[below * row..][..row];
            for x in 0..w as usize {
                let a = 2 * x * 4;
                let b = (2 * x + 1).min(self.width as usize - 1) * 4;
                let four = [&top[a..a + 4], &top[b..b + 4], &bottom[a..a + 4], &bottom[b..b + 4]];
                rgba.extend_from_slice(&average(four));
            }
        }
        Self {
            width: w,
            height: h,
            rgba,
        }
    }

    /// Make almost transparent pixels fully transparent, see
    /// [`crate::dds::HAZE`].
    pub fn clear_haze(&mut self) {
        for c in self.rgba.chunks_exact_mut(4).filter(|c| c[3] <= crate::dds::HAZE) {
            c.fill(0);
        }
    }

    /// Decode a PNG file of any colour type.
    pub fn from_png(data: &[u8]) -> Result<Self> {
        let bad = |e: png::DecodingError| Error::Invalid(format!("PNG: {e}"));
        let mut decoder = png::Decoder::new(data);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(bad)?;
        let (width, height) = (reader.info().width, reader.info().height);
        if width > MAX_SIDE || height > MAX_SIDE {
            return Err(Error::Invalid(format!("PNG of {width}x{height}")));
        }
        let mut raw = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut raw).map_err(bad)?;
        raw.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => raw,
            png::ColorType::Rgb => raw.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            png::ColorType::GrayscaleAlpha => {
                raw.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect()
            }
            png::ColorType::Grayscale => raw.iter().flat_map(|&v| [v, v, v, 255]).collect(),
            png::ColorType::Indexed => return Err(Error::Invalid("PNG palette left over".into())),
        };
        let p = Self {
            width,
            height,
            rgba,
        };
        if p.rgba.len() != width as usize * height as usize * 4 {
            return Err(Error::Invalid("PNG of unexpected length".into()));
        }
        Ok(p)
    }

    /// Encode as PNG (for tests and the inspection program).
    pub fn to_png(&self) -> Result<Vec<u8>> {
        let bad = |e: png::EncodingError| Error::Invalid(format!("PNG: {e}"));
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(bad)?;
        writer.write_image_data(&self.rgba).map_err(bad)?;
        writer.finish().map_err(bad)?;
        Ok(out)
    }
}

/// Mean of four pixels; colours count by their alpha.
pub(crate) fn average(four: [&[u8]; 4]) -> [u8; 4] {
    let alpha: u32 = four.iter().map(|p| p[3] as u32).sum();
    if alpha == 0 {
        return [0; 4];
    }
    if alpha == 4 * 255 {
        let mean = |c: usize| ((four.iter().map(|p| p[c] as u32).sum::<u32>() + 2) / 4) as u8;
        return [mean(0), mean(1), mean(2), 255];
    }
    let mut out = [0, 0, 0, ((alpha + 2) / 4) as u8];
    for (c, o) in out.iter_mut().enumerate().take(3) {
        let sum: u32 = four.iter().map(|p| p[c] as u32 * p[3] as u32).sum();
        *o = ((sum + alpha / 2) / alpha) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_ignores_the_colour_of_transparent_pixels() {
        let mut p = Picture::new(3, 2);
        p.set_pixel(0, 0, [200, 100, 50, 255]);
        p.set_pixel(1, 0, [0, 255, 0, 0]);
        p.set_pixel(2, 1, [10, 20, 30, 255]);
        let h = p.half();
        assert_eq!((h.width, h.height), (2, 1));
        assert_eq!(h.pixel(0, 0), [200, 100, 50, 64]);
        // the missing fourth column repeats the third
        assert_eq!(h.pixel(1, 0), [10, 20, 30, 128]);
    }

    #[test]
    fn turning_back() {
        // the packer turns clockwise: first row becomes last column
        let mut turned = Picture::new(2, 3);
        turned.set_pixel(1, 0, [1; 4]);
        turned.set_pixel(1, 2, [2; 4]);
        let p = turned.turned_back();
        assert_eq!((p.width, p.height), (3, 2));
        assert_eq!((p.pixel(0, 0), p.pixel(2, 0)), ([1; 4], [2; 4]));
    }

    #[test]
    fn png_there_and_back() {
        let mut p = Picture::new(5, 4);
        p.set_pixel(4, 3, [1, 2, 3, 4]);
        let data = p.to_png().unwrap();
        assert_eq!(Picture::from_png(&data).unwrap(), p);
        for n in 0..data.len() {
            assert!(Picture::from_png(&data[..n]).is_err() || n + 12 >= data.len());
        }
    }

    #[test]
    fn crop_checks_its_rectangle() {
        let p = Picture::new(4, 4);
        assert!(p.crop(Rect { x: 1, y: 1, w: 3, h: 3 }).is_ok());
        assert!(p.crop(Rect { x: 2, y: 1, w: 3, h: 3 }).is_err());
        assert!(p.crop(Rect { x: u32::MAX, y: 0, w: 2, h: 1 }).is_err());
    }
}
