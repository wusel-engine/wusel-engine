//! LSB-first bit reader (/: the packet is one little-endian bit string; a
//! field's first bit is its least significant).

#[derive(Clone)]
pub struct Bits<'a> {
    data: &'a [u8],
    /// Bit position.
    pos: usize,
    /// Total bits.
    len: usize,
}

impl<'a> Bits<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Bits {
            data,
            pos: 0,
            len: data.len() * 8,
        }
    }

    #[allow(dead_code)]
    pub fn pos(&self) -> usize {
        self.pos
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn left(&self) -> usize {
        self.len.saturating_sub(self.pos)
    }

    /// Up to 32 bits; reads past the end give zeros (callers check `left`
    /// where it matters).
    #[inline]
    pub fn read(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let byte = self.pos >> 3;
        let shift = (self.pos & 7) as u32;
        let mut v: u64 = 0;
        if byte + 8 <= self.data.len() {
            v = u64::from_le_bytes(self.data[byte..byte + 8].try_into().unwrap());
        } else {
            for (i, b) in self.data.iter().skip(byte).take(8).enumerate() {
                v |= (*b as u64) << (8 * i);
            }
        }
        self.pos += n as usize;
        ((v >> shift) & ((1u64 << n) - 1)) as u32
    }

    #[inline]
    pub fn bit(&mut self) -> bool {
        self.read(1) != 0
    }

    /// Peek up to 32 bits without advancing.
    #[inline]
    pub fn peek(&self, n: u32) -> u32 {
        self.clone().read(n)
    }

    pub fn skip(&mut self, n: usize) {
        self.pos += n;
    }

    /// Advance to the next multiple of 32 bits (from the start).
    pub fn align32(&mut self) {
        self.pos = (self.pos + 31) & !31;
    }

    #[allow(dead_code)]
    pub fn seek(&mut self, pos: usize) {
        self.pos = pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsb_first() {
        let mut b = Bits::new(&[0b1010_0110, 0xff, 0x01]);
        assert_eq!(b.read(1), 0);
        assert_eq!(b.read(2), 0b11);
        assert_eq!(b.read(5), 0b10100);
        assert_eq!(b.read(9), 0x1ff);
        assert_eq!(b.left(), 7);
        b.align32();
        assert_eq!(b.pos(), 32);
    }
}
