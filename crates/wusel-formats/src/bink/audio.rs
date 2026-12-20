//! Bink audio, RDFT variant. Stereo is decoded as one interleaved
//! signal, so a block's output is already interleaved.

use super::bits::Bits;
use super::AudioTrack;
use crate::{Error, Result};

/// Critical frequencies.
const CRIT: [u32; 25] = [
    100, 200, 300, 400, 510, 630, 770, 920, 1080, 1270, 1480, 1720, 2000, 2320, 2700, 3150, 3700,
    4400, 5300, 6400, 7700, 9500, 12000, 15500, 24500,
];
/// Run lengths in units of 8 coefficients.
const RLE: [usize; 16] = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 32, 64];

pub struct AudioDecoder {
    rate: u32,
    channels: usize,
    /// Transform length N (interleaved samples).
    n: usize,
    overlap: usize,
    scale: f32,
    quant: [f32; 96],
    bands: Vec<usize>,
    old_rev: bool,
    prev: Vec<f32>,
    first: bool,
    coef: Vec<f32>,
    fft: Fft,
    out: Vec<f32>,
}

impl AudioDecoder {
    pub fn new(t: &AudioTrack) -> Result<AudioDecoder> {
        if t.flags & 0x1000 != 0 {
            return Err(Error::Invalid("Bink DCT audio is not supported".into()));
        }
        let rate = t.sample_rate as u32;
        if rate == 0 {
            return Err(Error::Invalid("Bink audio: sample rate 0".into()));
        }
        let channels = if t.flags & 0x2000 != 0 { 2 } else { 1 };
        let old_rev = t.revision == b'b';
        let mut bits = if rate < 22050 {
            9
        } else if rate < 44100 {
            10
        } else {
            11
        };
        if !old_rev && channels == 2 {
            bits += 1;
        }
        let n = 1usize << bits;
        let eff = rate * channels as u32;
        let scale = 2.0 / ((n as f32).sqrt() * 32768.0);
        let mut quant = [0f32; 96];
        for (i, q) in quant.iter_mut().enumerate() {
            *q = (0.152_891_647_872_219_54_f32 * i as f32).exp() * scale;
        }
        let half = (eff + 1) / 2;
        let nb = (1..=24)
            .find(|&k| half <= CRIT[k - 1])
            .unwrap_or(25);
        let mut bands = vec![2usize];
        for c in &CRIT[..nb - 1] {
            bands.push(((*c as u64 * n as u64 / half as u64) as usize) & !1);
        }
        bands.push(n);
        Ok(AudioDecoder {
            rate,
            channels,
            n,
            overlap: n / 16,
            scale,
            quant,
            bands,
            old_rev,
            prev: vec![0.0; n / 16],
            first: true,
            coef: vec![0.0; n],
            fft: Fft::new(n),
            out: vec![0.0; n],
        })
    }

    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    pub fn channels(&self) -> usize {
        self.channels
    }

    /// Decode one audio packet (the track's bytes of a frame), appending
    /// interleaved samples (±1.0 full scale) to `pcm`; the output is cut
    /// to the packet's reported size.
    pub fn decode(&mut self, packet: &[u8], pcm: &mut Vec<f32>) -> Result<()> {
        if packet.len() < 4 {
            return Ok(());
        }
        let reported = u32::from_le_bytes(packet[..4].try_into().unwrap()) as usize / 2;
        let start = pcm.len();
        let mut b = Bits::new(packet);
        b.skip(32);
        while b.left() > 0 {
            self.block(&mut b)?;
            b.align32();
            pcm.extend_from_slice(&self.out[..self.n - self.overlap]);
        }
        if reported > 0 && pcm.len() - start > reported {
            pcm.truncate(start + reported);
        }
        Ok(())
    }

    fn float(&self, b: &mut Bits) -> f32 {
        if self.old_rev {
            return f32::from_bits(b.read(32));
        }
        let p = b.read(5) as i32;
        let m = b.read(23) as f32;
        let v = m * (2f32).powi(p - 23);
        if b.bit() { -v } else { v }
    }

    fn block(&mut self, b: &mut Bits) -> Result<()> {
        let n = self.n;
        let nb = self.bands.len() - 1;
        if b.left() < 58 + 8 * nb {
            return Err(Error::Invalid("Bink audio: short block".into()));
        }
        let f0 = self.float(b) * self.scale;
        let f1 = self.float(b) * self.scale;
        let c = &mut self.coef;
        c[0] = f0;
        c[1] = f1;
        let mut q = [0f32; 25];
        for qk in q.iter_mut().take(nb) {
            *qk = self.quant[(b.read(8) as usize).min(95)];
        }
        let mut band = 0usize;
        let mut i = 2usize;
        while i < n {
            let len = if self.old_rev {
                16
            } else if b.bit() {
                RLE[b.read(4) as usize] * 8
            } else {
                8
            };
            let end = (i + len).min(n);
            let w = b.read(4);
            if w == 0 {
                c[i..end].fill(0.0);
                i = end;
                continue;
            }
            while i < end {
                while band + 1 < nb && i >= self.bands[band + 1] {
                    band += 1;
                }
                let a = b.read(w);
                c[i] = if a == 0 {
                    0.0
                } else {
                    let v = a as f32 * q[band];
                    if b.bit() { -v } else { v }
                };
                i += 1;
            }
        }
        // inverse RDFT
        self.fft.inverse_real(&self.coef, &mut self.out);
        let v = self.overlap;
        if !self.first {
            for i in 0..v {
                self.out[i] =
                    (self.prev[i] * (v - i) as f32 + self.out[i] * i as f32) / v as f32;
            }
        }
        self.first = false;
        self.prev.copy_from_slice(&self.out[n - v..]);
        Ok(())
    }
}

/// Radix-2 complex FFT used for the inverse real transform.
struct Fft {
    n: usize,
    /// e^(+2πik/N), k < N/2.
    tw: Vec<(f64, f64)>,
    rev: Vec<usize>,
    buf: Vec<(f64, f64)>,
}

impl Fft {
    fn new(n: usize) -> Fft {
        let bits = n.trailing_zeros();
        let tw = (0..n / 2)
            .map(|k| {
                let a = 2.0 * std::f64::consts::PI * k as f64 / n as f64;
                (a.cos(), a.sin())
            })
            .collect();
        let rev = (0..n)
            .map(|i| if bits == 0 { 0 } else { i.reverse_bits() >> (usize::BITS - bits) })
            .collect();
        Fft {
            n,
            tw,
            rev,
            buf: vec![(0.0, 0.0); n],
        }
    }

    /// x[n] = ½(c0 + (−1)ⁿ c1) + Σ c[2k]cos(2πkn/N) + c[2k+1]sin(2πkn/N).
    fn inverse_real(&mut self, c: &[f32], x: &mut [f32]) {
        let n = self.n;
        // Y[0] = c0/2, Y[N/2] = c1/2, Y[k] = c[2k] − i c[2k+1], Re(IFFT(Y))
        for v in self.buf.iter_mut() {
            *v = (0.0, 0.0);
        }
        let mut put = |k: usize, v: (f64, f64)| self.buf[self.rev[k]] = v;
        put(0, (c[0] as f64 * 0.5, 0.0));
        put(n / 2, (c[1] as f64 * 0.5, 0.0));
        for k in 1..n / 2 {
            put(k, (c[2 * k] as f64, -(c[2 * k + 1] as f64)));
        }
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for s in (0..n).step_by(len) {
                for j in 0..len / 2 {
                    let w = self.tw[j * step];
                    let (a, b) = (self.buf[s + j], self.buf[s + j + len / 2]);
                    let t = (b.0 * w.0 - b.1 * w.1, b.0 * w.1 + b.1 * w.0);
                    self.buf[s + j] = (a.0 + t.0, a.1 + t.1);
                    self.buf[s + j + len / 2] = (a.0 - t.0, a.1 - t.1);
                }
            }
            len *= 2;
        }
        for (o, v) in x.iter_mut().zip(&self.buf) {
            *o = v.0 as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rdft_matches_formula() {
        let n = 16;
        let mut f = Fft::new(n);
        let c: Vec<f32> = (0..n).map(|i| ((i * 7 % 5) as f32) - 2.0).collect();
        let mut x = vec![0.0; n];
        f.inverse_real(&c, &mut x);
        for t in 0..n {
            let mut s = 0.5 * (c[0] as f64 + if t % 2 == 0 { c[1] } else { -c[1] } as f64);
            for k in 1..n / 2 {
                let a = 2.0 * std::f64::consts::PI * (k * t) as f64 / n as f64;
                s += c[2 * k] as f64 * a.cos() + c[2 * k + 1] as f64 * a.sin();
            }
            assert!((s - x[t] as f64).abs() < 1e-4, "{t}: {s} vs {}", x[t]);
        }
    }

    #[test]
    fn bands_22050_stereo() {
        let d = AudioDecoder::new(&AudioTrack {
            id: 0,
            sample_rate: 22050,
            flags: 0xE000,
            revision: b'i',
        })
        .unwrap();
        assert_eq!(d.n, 2048);
        assert_eq!(&d.bands[..6], &[2, 8, 18, 26, 36, 46]);
        assert_eq!(d.bands[24], 1438);
        assert_eq!(d.bands.len(), 26);
    }
}
