// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! What the files contain, from JSettlers' tables. Everything is a
//! [`PictureRef`], to be loaded with [`crate::graphics::Graphics::picture`].
//!
//! | DAT files | Contents |
//! |---|---|
//! | 00 | ground textures ([`landscape`]) |
//! | 01 | trees, stones, fields, marks, goods ([`objects`], [`goods`]) |
//! | 02 | menus |
//! | 03 | buttons common to all peoples ([`ui`]) |
//! | 04 | panel backgrounds, selection marks |
//! | 06 | animals |
//! | 07, 08, 09, 99 | texts: missions, names, menus, settings ([`crate::gfx::DatFile::text`]) |
//! | 10, 20, 30, 40 | bearers of the Romans, Egyptians, Asians, Amazons ([`settlers`]) |
//! | 11, 21, 31, 41 | workers |
//! | 12, 22, 32, 42 | soldiers |
//! | 13, 23, 33, 43 | buildings ([`buildings`]) |
//! | 14, 24, 34, 44 | buttons of the people: buildings, settlers, spells |
//! | 36, 46 | ships |

mod buildings;
mod goods;
mod kinds;
pub mod landscape;
pub mod machines;
pub mod objects;
pub mod settlers;
pub mod sounds;
pub mod ui;

pub use buildings::*;
pub use goods::STACK_FILE;
pub use kinds::*;

/// Names one picture in the graphics files, by Gold Edition numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PictureRef {
    /// Buildings, settlers and objects, with player-colour and shadow layers.
    Settler { file: u8, sequence: u16, frame: u16 },
    /// User interface.
    Gui { file: u8, index: u16 },
    /// Ground texture.
    Landscape { file: u8, index: u16 },
}

impl PictureRef {
    pub const fn settler(file: u8, sequence: u16, frame: u16) -> Self {
        Self::Settler {
            file,
            sequence,
            frame,
        }
    }

    pub const fn gui(file: u8, index: u16) -> Self {
        Self::Gui { file, index }
    }

    pub const fn landscape(texture: u16) -> Self {
        Self::Landscape {
            file: landscape::FILE,
            index: texture,
        }
    }

    /// Interface pictures in another size: 0 small, 1 medium, 2 large. For
    /// panel backgrounds the size is the frame.
    pub const fn sized(self, size: u8) -> Self {
        let size = if size > 2 { 2 } else { size as u16 };
        match self {
            Self::Gui { file, index } => Self::Gui {
                file,
                index: index + size,
            },
            Self::Settler {
                file,
                sequence,
                frame,
            } => Self::Settler {
                file,
                sequence,
                frame: frame + size,
            },
            other => other,
        }
    }

    pub const fn file(self) -> u8 {
        match self {
            Self::Settler { file, .. } | Self::Gui { file, .. } | Self::Landscape { file, .. } => {
                file
            }
        }
    }
}
