//! 16-bit checksum over map file contents: a table-driven CRC-16 built from
//! polynomial 0x8005, with the result's bytes swapped. The table construction
//! (including its partial bit reflection) follows Settlers.ts (MIT, Thomas
//! Zeugner) — see NOTICE.md.

const fn table() -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        // reflect the 8-bit index
        let mut v: u32 = 0;
        let mut j = 0;
        while j < 8 {
            if (i >> j) & 1 != 0 {
                v |= 1 << (7 - j);
            }
            j += 1;
        }
        // eight MSB-first CRC rounds
        v <<= 8;
        let mut r = 0;
        while r < 8 {
            v = if v & 0x8000 != 0 {
                (v << 1) ^ 0x8005
            } else {
                v << 1
            };
            r += 1;
        }
        // reflect bits 0..14 into bits 15..1; bit 0 keeps its value
        let src = v;
        let mut j = 15;
        while j > 0 {
            if (src >> (15 - j)) & 1 != 0 {
                v |= 1 << j;
            } else {
                v &= !(1 << j);
            }
            j -= 1;
        }
        t[i] = v as u16;
        i += 1;
    }
    t
}

static TABLE: [u16; 256] = table();

pub fn checksum(data: &[u8]) -> u16 {
    let mut key: u16 = 0;
    for &b in data {
        key = (key >> 8) ^ TABLE[((b as u16 ^ key) & 0xFF) as usize];
    }
    key.rotate_left(8)
}
