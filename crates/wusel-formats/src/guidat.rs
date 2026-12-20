//! GUI layouts `Menu/GUISet*.DAT`: containers with a background image and
//! a list of controls.

use crate::{Error, Result, read_file, reader::Reader};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Control {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub image: u16,
    /// Control id passed to the dialog logic.
    pub id: u16,
    pub edit_max: u8,
    pub edit_flags: u8,
    pub pressed_image: u16,
    /// Text ids (0xFFFF = none).
    pub tooltip: u16,
    pub tooltip_extra: u16,
    pub kind: u8,
    pub font: u8,
    pub state: u8,
    pub group: u8,
    pub param2: i8,
    pub text_format: u8,
}

#[derive(Debug, Clone)]
pub struct Container {
    pub index: usize,
    pub slot: u16,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub background: u16,
    pub flags: u16,
    pub controls: Vec<Control>,
}

pub struct GuiDat {
    pub containers: Vec<Option<Container>>,
}

impl GuiDat {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&read_file(path)?)
    }

    pub fn parse(d: &[u8]) -> Result<Self> {
        let mut r = Reader::new(d);
        let version = r.u32()?;
        if version != 1 {
            return Err(Error::Invalid(format!("GUI DAT version {version}")));
        }
        let count = r.u32()? as usize;
        r.u32()?;
        r.u32()?;
        let offsets: Vec<u32> = (0..count).map(|_| r.u32()).collect::<Result<_>>()?;
        let mut containers = Vec::with_capacity(count);
        for (index, &off) in offsets.iter().enumerate() {
            if off == 0 {
                containers.push(None);
                continue;
            }
            let mut c = Reader::at(d, off as usize);
            let slot = c.u16()?;
            let x = c.u16()?;
            let y = c.u16()?;
            let width = c.u16()?;
            let height = c.u16()?;
            let background = c.u16()?;
            let n = c.u16()? as usize;
            let flags = c.u16()?;
            let mut controls = Vec::with_capacity(n);
            for _ in 0..n {
                let b = c.bytes(36)?;
                let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
                controls.push(Control {
                    x: u16_at(0),
                    y: u16_at(2),
                    width: u16_at(4),
                    height: u16_at(6),
                    image: u16_at(8),
                    id: u16_at(10),
                    edit_max: b[12],
                    edit_flags: b[13],
                    pressed_image: u16_at(14),
                    tooltip: u16_at(20),
                    tooltip_extra: u16_at(22),
                    kind: b[24],
                    font: if b[26] >= 19 { 0 } else { b[26] },
                    state: b[27],
                    group: b[28],
                    param2: b[30] as i8,
                    text_format: b[32],
                });
            }
            containers.push(Some(Container {
                index,
                slot,
                x,
                y,
                width,
                height,
                background,
                flags,
                controls,
            }));
        }
        Ok(GuiDat { containers })
    }
}
