//! Reading name tables from the user's own `S4_Main.exe`: arrays of `(u32
//! id, u32 address of ASCII name)`.

use crate::{Error, Result};

pub struct Pe<'a> {
    data: &'a [u8],
    image_base: u32,
    /// RVA of the resource directory (0 = none).
    rsrc: u32,
    /// (virtual address, virtual size, raw offset, raw size)
    sections: Vec<(u32, u32, u32, u32)>,
}

impl<'a> Pe<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        let rd = |o: usize| -> Result<u32> {
            data.get(o..o + 4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .ok_or(Error::Eof(o))
        };
        let rd16 = |o: usize| -> Result<u16> {
            data.get(o..o + 2)
                .map(|b| u16::from_le_bytes(b.try_into().unwrap()))
                .ok_or(Error::Eof(o))
        };
        if !data.starts_with(b"MZ") {
            return Err(Error::Invalid("not a PE file".into()));
        }
        let pe = rd(0x3C)? as usize;
        if data.get(pe..pe + 4) != Some(b"PE\0\0") {
            return Err(Error::Invalid("no PE header".into()));
        }
        let nsec = rd16(pe + 6)? as usize;
        let opt = pe + 24;
        let image_base = rd(opt + 28)?;
        let sec0 = opt + rd16(pe + 20)? as usize;
        // data directory 2 (resources); PE32 has the directories at +96
        let dirs = if rd16(opt)? == 0x20B { opt + 112 } else { opt + 96 };
        let rsrc = rd(dirs + 2 * 8).unwrap_or(0);
        let sections = (0..nsec)
            .map(|i| {
                let s = sec0 + i * 40;
                Ok((rd(s + 12)?, rd(s + 8)?, rd(s + 20)?, rd(s + 16)?))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            data,
            image_base,
            rsrc,
            sections,
        })
    }

    fn va_to_offset(&self, va: u32) -> Option<usize> {
        let rva = va.checked_sub(self.image_base)?;
        self.sections
            .iter()
            .find(|&&(v, vs, _, rs)| rva >= v && rva < v + vs.max(rs))
            .map(|&(v, _, raw, _)| (rva - v + raw) as usize)
    }

    fn offset_to_va(&self, off: usize) -> Option<u32> {
        let off = off as u32;
        self.sections
            .iter()
            .find(|&&(_, _, raw, rs)| off >= raw && off < raw + rs)
            .map(|&(v, _, raw, _)| off - raw + v + self.image_base)
    }

    fn cstr(&self, va: u32) -> Option<&'a str> {
        let o = self.va_to_offset(va)?;
        let end = o + self.data.get(o..)?.iter().take(256).position(|&b| b == 0)?;
        let s = std::str::from_utf8(&self.data[o..end]).ok()?;
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_graphic())).then_some(s)
    }

    /// The name table whose entry 0 is named `first_name`.
    pub fn name_table(&self, first_name: &str) -> Option<Vec<String>> {
        let mut needle = first_name.as_bytes().to_vec();
        needle.push(0);
        let name_off = self
            .data
            .windows(needle.len())
            .position(|w| w == needle.as_slice())?;
        let va = self.offset_to_va(name_off)?.to_le_bytes();
        let mut start = 0;
        while let Some(p) = self.data[start..].windows(4).position(|w| w == va) {
            let ptr_off = start + p;
            start = ptr_off + 1;
            let Some(table) = ptr_off.checked_sub(4) else {
                continue;
            };
            if self.data[table..table + 4] != [0, 0, 0, 0] {
                continue;
            }
            let mut names = Vec::new();
            loop {
                let e = table + names.len() * 8;
                let Some(b) = self.data.get(e..e + 8) else {
                    break;
                };
                let id = u32::from_le_bytes(b[0..4].try_into().unwrap());
                let ptr = u32::from_le_bytes(b[4..8].try_into().unwrap());
                if id as usize != names.len() {
                    break;
                }
                let Some(n) = self.cstr(ptr) else { break };
                names.push(n.to_string());
            }
            if !names.is_empty() {
                return Some(names);
            }
        }
        None
    }

    /// Where smoke rises from damaged towers. The table is found by its look: nothing else in the
    /// file has the numbers of smoke effects, each with a place near by, in these ranks.
    pub fn tower_smoke(&self) -> Option<TowerSmoke> {
        const SMOKE: std::ops::RangeInclusive<i32> = 67..=90;
        const NUMBERS: usize = 5 * 3 * 5 * 3;
        let int = |o: usize| self.data.get(o..o + 4).map(|b| i32::from_le_bytes(b.try_into().unwrap()));
        let table = |start: usize| -> Option<TowerSmoke> {
            let mut all = TowerSmoke::default();
            for (i, puff) in all.iter_mut().flatten().flatten().enumerate() {
                let [effect, x, y] = [0, 1, 2].map(|k| int(start + (i * 3 + k) * 4));
                let (effect, x, y) = (effect?, x?, y?);
                // (the Dark Tribe has no towers)
                let there = i / 15 != 3;
                let fits = if there { SMOKE.contains(&effect) } else { effect == 0 };
                if !fits || x.abs() > 400 || y.abs() > 400 {
                    return None;
                }
                *puff = Puff { effect: effect as u8, at: [x as i16, y as i16] };
            }
            Some(all)
        };
        let last = self.data.len().checked_sub(NUMBERS * 4)?;
        (0..=last).step_by(4).find_map(table)
    }

    fn u16_at(&self, o: usize) -> Option<u16> {
        Some(u16::from_le_bytes(self.data.get(o..o + 2)?.try_into().ok()?))
    }

    fn u32_at(&self, o: usize) -> Option<u32> {
        Some(u32::from_le_bytes(self.data.get(o..o + 4)?.try_into().ok()?))
    }

    /// Raw data of resource `rtype`/`id` (first language).
    pub fn resource(&self, rtype: u32, id: u32) -> Option<&'a [u8]> {
        if self.rsrc == 0 {
            return None;
        }
        let base = self.va_to_offset(self.image_base + self.rsrc)?;
        // one directory level: the entry with this id (or the first one)
        let find = |dir: usize, want: Option<u32>| -> Option<u32> {
            let named = self.u16_at(dir + 12)? as usize;
            let ids = self.u16_at(dir + 14)? as usize;
            (0..named + ids).find_map(|i| {
                let e = dir + 16 + i * 8;
                let name = self.u32_at(e)?;
                let off = self.u32_at(e + 4)?;
                (want.is_none() || (i >= named && Some(name) == want)).then_some(off)
            })
        };
        let sub = |off: u32| (off & 0x8000_0000 != 0).then(|| base + (off & 0x7FFF_FFFF) as usize);
        let l1 = sub(find(base, Some(rtype))?)?;
        let l2 = sub(find(l1, Some(id))?)?;
        let leaf = find(l2, None)?;
        let entry = base + (leaf & 0x7FFF_FFFF) as usize;
        let rva = self.u32_at(entry)?;
        let size = self.u32_at(entry + 4)? as usize;
        let o = self.va_to_offset(self.image_base + rva)?;
        self.data.get(o..o + size)
    }

    /// Cursor of group-cursor resource `id`: the first image as RGBA
    /// (monochrome AND/XOR masks: transparent, black, white; inverting
    /// pixels are drawn black), with its size and hotspot.
    pub fn cursor(&self, id: u32) -> Option<Cursor> {
        let group = self.resource(12, id)?;
        let count = u16::from_le_bytes(group.get(4..6)?.try_into().ok()?);
        if count == 0 {
            return None;
        }
        let img_id = u16::from_le_bytes(group.get(6 + 12..6 + 14)?.try_into().ok()?);
        let d = self.resource(1, img_id as u32)?;
        let r16 = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes(b.try_into().unwrap()));
        let r32 = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let hot = (r16(0)?, r16(2)?);
        let bih = 4;
        let hdr = r32(bih)? as usize;
        let w = r32(bih + 4)? as usize;
        let h = r32(bih + 8)? as usize / 2;
        let bpp = r16(bih + 14)?;
        if bpp != 1 || w == 0 || h == 0 || w > 256 || h > 256 {
            return None;
        }
        let colors = match r32(bih + 32)? {
            0 => 2,
            n => n as usize,
        };
        let stride = w.div_ceil(32) * 4;
        let xor = bih + hdr + colors * 4;
        let and = xor + stride * h;
        let bit = |o: usize, x: usize, y: usize| -> Option<bool> {
            let row = o + (h - 1 - y) * stride; // bottom-up
            Some(d.get(row + x / 8)? & (0x80 >> (x % 8)) != 0)
        };
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let (a, x1) = (bit(and, x, y)?, bit(xor, x, y)?);
                let px = match (a, x1) {
                    (true, false) => [0, 0, 0, 0],
                    (false, true) => [255, 255, 255, 255],
                    _ => [0, 0, 0, 255],
                };
                rgba[(y * w + x) * 4..][..4].copy_from_slice(&px);
            }
        }
        Some(Cursor {
            width: w as u16,
            height: h as u16,
            hotspot: hot,
            rgba,
        })
    }

    /// Bitmap resource `id` with sixteen colours as a mark over the picture: pure black and pure
    /// white are drawn, everything else is transparent. The hotspot is left at the corner.
    pub fn mark(&self, id: u32) -> Option<Cursor> {
        let d = self.resource(2, id)?;
        let r32 = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let (hdr, w, h) = (r32(0)? as usize, r32(4)? as usize, r32(8)? as usize);
        let bpp = u16::from_le_bytes(d.get(14..16)?.try_into().ok()?);
        if bpp != 4 || r32(16)? != 0 || w == 0 || h == 0 || w > 256 || h > 256 {
            return None;
        }
        let colors = match r32(32)? as usize {
            0 => 16,
            n => n.min(16),
        };
        let rows = hdr + colors * 4;
        let stride = (w * 4).div_ceil(32) * 4;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let two = *d.get(rows + (h - 1 - y) * stride + x / 2)?; // bottom-up
                let n = usize::from(if x % 2 == 0 { two >> 4 } else { two & 15 });
                rgba.extend(match r32(hdr + n * 4).filter(|_| n < colors)? & 0xFF_FFFF {
                    0 => [0, 0, 0, 255],
                    0xFF_FFFF => [255; 4],
                    _ => [0; 4],
                });
            }
        }
        Some(Cursor { width: w as u16, height: h as u16, hotspot: (0, 0), rgba })
    }
}

/// One smoke of a damaged tower: the effect and its place beside the house's point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Puff {
    pub effect: u8,
    pub at: [i16; 2],
}

/// For each tribe (0 Romans, 1 Vikings, 2 Mayans, 3 Dark Tribe, 4 Trojans) and each tower (small,
/// big, castle) the smokes in the order in which they appear.
pub type TowerSmoke = [[[Puff; 5]; 3]; 5];

/// A Windows cursor resource, decoded.
pub struct Cursor {
    pub width: u16,
    pub height: u16,
    pub hotspot: (u16, u16),
    pub rgba: Vec<u8>,
}
