//! Little-endian cursor over a byte slice.

use crate::{Error, Result, invalid};

#[derive(Clone)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn at(data: &'a [u8], pos: usize) -> Self {
        Self { data, pos }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(n).ok_or(Error::Eof(self.pos))?;
        let bytes = self.data.get(self.pos..end).ok_or(Error::Eof(self.pos))?;
        self.pos = end;
        Ok(bytes)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.bytes(N)?);
        Ok(out)
    }

    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16> {
        self.array().map(u16::from_le_bytes)
    }

    pub fn i16(&mut self) -> Result<i16> {
        self.array().map(i16::from_le_bytes)
    }

    pub fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    /// Reads the given bytes or fails.
    pub fn expect(&mut self, wanted: &[u8]) -> Result<()> {
        let pos = self.pos;
        if self.bytes(wanted.len())? != wanted {
            return invalid(format!("unexpected signature at offset {pos}"));
        }
        Ok(())
    }

    /// Pointer table: a kind, the block's size, the count and the pointers.
    /// Graphics and sound files share it.
    pub(crate) fn pointer_table(&mut self) -> Result<(u32, Vec<u32>)> {
        let kind = self.u32()?;
        let bytes = self.u16()? as usize;
        let count = self.u16()? as usize;
        if bytes != (count * 4 + 8) & 0xffff {
            return invalid(format!(
                "pointer table {kind:#x}: {count} entries do not fit {bytes} bytes"
            ));
        }
        let pointers = (0..count).map(|_| self.u32()).collect::<Result<_>>()?;
        Ok((kind, pointers))
    }
}
