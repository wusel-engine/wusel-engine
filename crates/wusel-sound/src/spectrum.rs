// SPDX-License-Identifier: GPL-3.0-or-later

//! Measures sound: how loud it is, and how loud at one frequency. For tests and tools.

use std::f64::consts::TAU;

/// Effective value.
pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|&v| v as f64 * v as f64).sum::<f64>() / x.len().max(1) as f64).sqrt() as f32
}

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// Decibels relative to full scale.
pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

/// Under a Hann window, which keeps loud parts from leaking to other frequencies.
fn windowed(x: &[f32]) -> Vec<f64> {
    let step = TAU / x.len().max(1) as f64;
    x.iter().enumerate().map(|(i, &v)| v as f64 * (0.5 - 0.5 * (step * i as f64).cos())).collect()
}

/// One term of a Fourier transform.
fn term(windowed: &[f64], rate: f32, hz: f32) -> f32 {
    let (sin, cos) = (TAU * hz as f64 / rate as f64).sin_cos();
    let (mut re, mut im, mut x, mut y) = (0f64, 0f64, 1f64, 0f64);
    for v in windowed {
        re += v * x;
        im += v * y;
        (x, y) = (x * cos - y * sin, x * sin + y * cos);
    }
    ((re * re + im * im).sqrt() * 4.0 / windowed.len().max(1) as f64) as f32
}

/// Amplitude of the part of `x` (one channel) at `hz`.
pub fn level_at(x: &[f32], rate: f32, hz: f32) -> f32 {
    term(&windowed(x), rate, hz)
}

/// The loudest frequency within a semitone around `hz`, to a hundredth of a semitone.
pub fn loudest_near(x: &[f32], rate: f32, hz: f32) -> f32 {
    let x = windowed(x);
    let at = |cents: i32| hz * 2f32.powf(cents as f32 / 1200.0);
    let best = |around: i32, step: i32| {
        let candidates = (-12..=12).map(|c| around + step * c);
        let levels = candidates.map(|c| (c, term(&x, rate, at(c))));
        levels.max_by(|a, b| a.1.total_cmp(&b.1)).map_or(around, |c| c.0)
    };
    at(best(best(0, 10), 1))
}

/// Measures a long piece bit by bit.
#[derive(Debug, Clone, Default)]
pub struct Meter {
    rate: u32,
    samples: u64,
    sum: f64,
    offset: f64,
    peak: f32,
    /// Samples that a device would cut off.
    pub clipped: u64,
    /// Loudest value of each tenth of a second so far, and of the current one.
    blocks: Vec<f32>,
    block: (u32, f32),
}

impl Meter {
    /// `rate`: stereo frames per second.
    pub fn new(rate: u32) -> Self {
        Self { rate, ..Self::default() }
    }

    pub fn add(&mut self, stereo: &[f32]) {
        for &x in stereo {
            let size = x.abs();
            self.sum += x as f64 * x as f64;
            self.offset += x as f64;
            self.peak = self.peak.max(size);
            self.clipped += (size > 1.0 || x.is_nan()) as u64;
            self.block = (self.block.0 + 1, self.block.1.max(size));
            if self.block.0 >= self.rate / 5 {
                self.blocks.push(self.block.1);
                self.block = (0, 0.0);
            }
        }
        self.samples += stereo.len() as u64;
    }

    pub fn seconds(&self) -> f64 {
        self.samples as f64 / 2.0 / self.rate.max(1) as f64
    }

    pub fn rms(&self) -> f32 {
        (self.sum / self.samples.max(1) as f64).sqrt() as f32
    }

    pub fn peak(&self) -> f32 {
        self.peak
    }

    /// Mean value; should be near 0.
    pub fn offset(&self) -> f32 {
        (self.offset / self.samples.max(1) as f64) as f32
    }

    /// The longest silence in seconds, apart from the beginning and the end.
    pub fn gap(&self) -> f32 {
        let loud: Vec<usize> = (0..self.blocks.len()).filter(|&i| self.blocks[i] > 0.001).collect();
        loud.windows(2).map(|w| w[1] - w[0] - 1).max().unwrap_or(0) as f32 / 10.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_sine() {
        let x: Vec<f32> =
            (0..8000).map(|i| 0.5 * (TAU as f32 * 440.0 * i as f32 / 8000.0).sin()).collect();
        assert!((level_at(&x, 8000.0, 440.0) - 0.5).abs() < 0.01);
        assert!(level_at(&x, 8000.0, 660.0) < 0.001);
        assert!((loudest_near(&x, 8000.0, 430.0) - 440.0).abs() < 1.0);
        assert!((rms(&x) - 0.3535).abs() < 0.001 && (peak(&x) - 0.5).abs() < 0.001);
        assert!((db(0.5) + 6.02).abs() < 0.01);
    }

    #[test]
    fn meter() {
        let mut m = Meter::new(100);
        for x in [0.0, 0.5, 0.0, 0.0, 0.0, -1.5, 0.0] {
            m.add(&[x; 20]);
        }
        assert!((m.seconds() - 0.7).abs() < 1e-6);
        assert_eq!((m.peak(), m.clipped), (1.5, 20));
        assert!((m.gap() - 0.3).abs() < 1e-6 && (m.offset() + 1.0 / 7.0).abs() < 1e-6);
    }
}
