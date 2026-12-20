//! Stream cipher used for map/savegame chunk headers: Warren Ward's "ARA"
//! three-LFSR generator with the game's fixed key. Ported from Settlers.ts
//! (MIT, Thomas Zeugner) — see NOTICE.md.

pub struct AraCrypt {
    k: [u32; 3],
}

impl AraCrypt {
    /// The key the game uses for map files.
    pub const MAP_KEY: [u32; 3] = [0x3031_3233, 0x3435_3637, 0x3839_3031];

    pub fn new(key: [u32; 3]) -> Self {
        Self { k: key }
    }

    pub fn next_byte(&mut self) -> u8 {
        let [mut a, mut b, mut c] = self.k;
        let (mut bit_b, mut bit_c) = (b & 1, c & 1);
        let mut out = 0u32;
        for _ in 0..8 {
            if a & 1 != 0 {
                a = ((0x8000_0062 ^ a) >> 1) | 0x8000_0000;
                if b & 1 != 0 {
                    b = ((0x4000_0020 ^ b) >> 1) | 0xC000_0000;
                    bit_b = 1;
                } else {
                    b = (b >> 1) & 0x3FFF_FFFF;
                    bit_b = 0;
                }
            } else {
                a = (a >> 1) & 0x7FFF_FFFF;
                if c & 1 != 0 {
                    c = ((0x1000_0002 ^ c) >> 1) | 0xF000_0000;
                    bit_c = 1;
                } else {
                    c = (c >> 1) & 0x0FFF_FFFF;
                    bit_c = 0;
                }
            }
            out = (out << 1) | (bit_b ^ bit_c);
        }
        self.k = [a, b, c];
        out as u8
    }

    /// XOR `data` with a fresh map-key stream.
    pub fn decrypt_map(data: &[u8]) -> Vec<u8> {
        let mut c = Self::new(Self::MAP_KEY);
        data.iter().map(|&x| x ^ c.next_byte()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_is_stable() {
        let mut c = AraCrypt::new(AraCrypt::MAP_KEY);
        let first: Vec<u8> = (0..8).map(|_| c.next_byte()).collect();
        // decrypting zeros yields the key stream; round trip must be identity
        let data = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let enc = AraCrypt::decrypt_map(&data);
        assert_eq!(AraCrypt::decrypt_map(&enc), data);
        assert_eq!(AraCrypt::decrypt_map(&[0; 8]), first);
    }
}
