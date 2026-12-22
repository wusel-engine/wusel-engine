// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes WAVE files, to look at (or listen to) what comes out.

/// A complete WAVE file with 16 bits per sample. `samples` are interleaved.
pub fn wav(rate: u32, channels: u16, samples: &[f32]) -> Vec<u8> {
    let size = samples.len() as u32 * 2;
    let frame = channels * 2;
    let mut v = b"RIFF".to_vec();
    v.extend((36 + size).to_le_bytes());
    v.extend(b"WAVEfmt \x10\0\0\0\x01\0");
    v.extend(channels.to_le_bytes());
    v.extend(rate.to_le_bytes());
    v.extend((rate * frame as u32).to_le_bytes());
    v.extend(frame.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(size.to_le_bytes());
    v.extend(samples.iter().flat_map(|s| ((s * 32767.0).round() as i16).to_le_bytes()));
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_back() {
        let f = wav(8000, 2, &[0.5, -0.5, 1.0, -2.0]);
        let w = wusel_formats_s2::sound::Wave::parse(&f).unwrap();
        assert_eq!((w.rate, w.channels, w.bits), (8000, 2, 16));
        let s = w.samples();
        assert!((s[0] - 0.5).abs() < 1e-3 && (s[1] + 0.5).abs() < 1e-3);
        assert!(s[2] > 0.99 && s[3] <= -0.99);
    }
}
