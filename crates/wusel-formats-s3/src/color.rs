// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! The two 16-bit colour formats of the graphics files.

use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorFormat {
    /// Files named `*.7c003e01f.dat`.
    Rgb555,
    /// Files named `*.f8007e01f.dat`, the usual ones.
    Rgb565,
}

impl ColorFormat {
    pub const ALL: [ColorFormat; 2] = [ColorFormat::Rgb555, ColorFormat::Rgb565];

    /// End of the file name (the red, green and blue masks in hexadecimal).
    pub fn file_suffix(self) -> &'static str {
        match self {
            ColorFormat::Rgb555 => ".7c003e01f.dat",
            ColorFormat::Rgb565 => ".f8007e01f.dat",
        }
    }

    /// The five header bytes that tell the formats apart.
    pub fn signature(self) -> [u8; 5] {
        match self {
            ColorFormat::Rgb555 => [0x7c, 0x00, 0x00, 0xe0, 0x03],
            ColorFormat::Rgb565 => [0xf8, 0x00, 0x00, 0xe0, 0x07],
        }
    }

    pub fn from_signature(bytes: &[u8]) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|f| f.signature() == bytes)
            .ok_or_else(|| Error::Invalid(format!("unknown colour format {bytes:02x?}")))
    }

    /// Opaque RGBA.
    pub fn rgba(self, color: u16) -> [u8; 4] {
        match self {
            ColorFormat::Rgb555 => [x5(color >> 10), x5(color >> 5), x5(color), 255],
            ColorFormat::Rgb565 => [x5(color >> 11), x6(color >> 5), x5(color), 255],
        }
    }
}

/// Five bits to eight, rounded down: the edition hashes depend on it.
pub(crate) fn x5(c: u16) -> u8 {
    ((c & 31) as u32 * 255 / 31) as u8
}

fn x6(c: u16) -> u8 {
    ((c & 63) as u32 * 255 / 63) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        use ColorFormat::*;
        assert_eq!(Rgb565.rgba(0xf800), [255, 0, 0, 255]);
        assert_eq!(Rgb565.rgba(0x07e0), [0, 255, 0, 255]);
        assert_eq!(Rgb565.rgba(0x0021), [0, 4, 8, 255]);
        assert_eq!(Rgb555.rgba(0x7c00), [255, 0, 0, 255]);
        assert_eq!(Rgb555.rgba(0x03e1), [0, 255, 8, 255]);
        for f in ColorFormat::ALL {
            assert_eq!(ColorFormat::from_signature(&f.signature()).unwrap(), f);
        }
        assert!(ColorFormat::from_signature(b"abcde").is_err());
    }
}
