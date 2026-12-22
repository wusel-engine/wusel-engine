// SPDX-License-Identifier: GPL-3.0-or-later

//! A small synthesizer for the pieces of Settlers I and II: no samples, only sums of sines,
//! waves with moving loudness and coloured noise, and a little room around them.
//!
//! Instruments are made of two layers: a tone that lasts as long as the key is down
//! (strings, winds, voices, pads) and a strike whose partials fade one by one (harp, bells,
//! piano, guitar). What the pieces use has settings of its own in [`patch`]; every other
//! instrument of General MIDI gets those of a relative.

use crate::midi::{Channel, DRUMS, Event};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

pub use crate::fm::hertz;

const MOST_VOICES: usize = 64;
/// Quieter than this is silent.
const SILENT: f32 = 2e-5;
/// Loudness of everything, chosen so that the full pieces stay below the limiter.
const GAIN: f32 = 0.26;
/// Drums against the rest.
const DRUM_LEVEL: f32 = 0.6;
/// Frames between two looks at vibrato and tremolo.
const CONTROL: usize = 32;
const TABLE: usize = 2048;

/// Colours of lasting tones, by the strength of their harmonics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Wave {
    Strings,
    Horn,
    DoubleReed,
    Clarinet,
    Flute,
    Voices,
    Bass,
    Warm,
    Bright,
    Glass,
}

/// Strength of a resonance at `hz`.
fn formant(hz: f32, centre: f32, width: f32) -> f32 {
    1.0 / (1.0 + ((hz - centre) / width).powi(2))
}

impl Wave {
    /// Strength of harmonic `n` (from 1), which is heard at `hz`. Resonances of the
    /// instrument's body stay where they are when the note changes.
    fn harmonic(self, n: usize, hz: f32) -> f32 {
        let k = n as f32;
        let odd = n % 2 == 1;
        match self {
            Self::Strings => {
                let body = 0.45 + formant(hz, 500.0, 250.0) + 0.6 * formant(hz, 2400.0, 900.0);
                body / k * (-hz / 6000.0).exp()
            }
            Self::Horn => (0.4 + formant(hz, 380.0, 300.0)) / k.powf(0.7) * (-hz / 900.0).exp(),
            Self::DoubleReed => {
                (0.12 + formant(hz, 520.0, 160.0) + 0.7 * formant(hz, 1150.0, 260.0)) / k.powf(0.35)
                    * (-hz / 3500.0).exp()
            }
            Self::Clarinet => {
                let even = if odd { 1.0 } else { 0.12 + 0.04 * k.min(8.0) };
                even / k * (-hz / 4000.0).exp()
            }
            Self::Flute => [1.0, 0.32, 0.16, 0.05, 0.03, 0.01].get(n - 1).copied().unwrap_or(0.0),
            Self::Voices => {
                (0.06
                    + formant(hz, 680.0, 130.0)
                    + 0.6 * formant(hz, 1100.0, 150.0)
                    + 0.25 * formant(hz, 2700.0, 300.0))
                    / k.powf(0.5)
                    * (-hz / 5000.0).exp()
            }
            Self::Bass => 1.0 / k * (-hz / 700.0).exp(),
            Self::Warm => 1.0 / k.powf(1.4) * (-hz / 1500.0).exp(),
            Self::Bright => 1.0 / k * (-hz / 5000.0).exp(),
            Self::Glass => match n {
                1 => 1.0,
                2 => 0.15,
                4 => 0.4,
                6 => 0.12,
                9 => 0.1,
                _ => 0.0,
            },
        }
    }

    /// One period for the notes of an octave, without anything above half the rate, all
    /// waves equally loud.
    fn table(self, octave: u8, rate: f32) -> Arc<[f32]> {
        let middle = hertz(octave as f32 * 12.0 + 6.0);
        let top = hertz(octave as f32 * 12.0 + 13.0);
        let count = ((0.45 * rate / top) as usize).clamp(1, 60);
        let mut table = vec![0f32; TABLE];
        let mut power = 0.0;
        for n in 1..=count {
            let level = self.harmonic(n, middle * n as f32);
            power += level * level;
            // different phases keep the peaks low
            let phase = n as f32 * n as f32 * 0.7;
            for (i, v) in table.iter_mut().enumerate() {
                *v += level * (TAU * ((n * i) % TABLE) as f32 / TABLE as f32 + phase).sin();
            }
        }
        let scale = 0.5 / power.max(1e-9).sqrt();
        table.iter_mut().for_each(|v| *v *= scale);
        table.into()
    }
}

/// A tone that lasts while the key is down.
#[derive(Debug, Clone, Copy)]
struct Tone {
    wave: Wave,
    level: f32,
    /// Players, 1 to 3, and how far they are apart in cents.
    players: usize,
    spread: f32,
    /// Seconds; the tone falls to `sustain` within `decay`.
    attack: f32,
    decay: f32,
    sustain: f32,
    release: f32,
    /// Hertz, cents, seconds until it is there.
    vibrato: (f32, f32, f32),
    /// The loudness trembles: Hertz and depth.
    tremble: (f32, f32),
    breath: f32,
}

/// What rings after a strike.
#[derive(Debug, Clone, Copy)]
enum Partials {
    /// A string: number of harmonics, how quickly they get weaker (exponent), how much
    /// faster the higher ones fade, and stiffness, which puts them out of tune.
    String(usize, f32, f32, f32),
    /// Bars, bells, skins: frequency, level and duration relative to the lowest.
    Body(&'static [(f32, f32, f32)]),
}

#[derive(Debug, Clone, Copy)]
struct Strike {
    partials: Partials,
    level: f32,
    /// Seconds until 60 dB down, at the middle C; lower notes ring longer.
    ring: f32,
    /// The same after the key is up.
    release: f32,
    /// Noise of the hammer or the finger.
    knock: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct Patch {
    tone: Option<Tone>,
    strike: Option<Strike>,
}

const LASTING: Tone = Tone {
    wave: Wave::Warm,
    level: 1.0,
    players: 1,
    spread: 0.0,
    attack: 0.05,
    decay: 0.3,
    sustain: 0.85,
    release: 0.15,
    vibrato: (5.2, 0.0, 0.3),
    tremble: (0.0, 0.0),
    breath: 0.0,
};
const STRINGS: Tone = Tone {
    wave: Wave::Strings,
    players: 3,
    spread: 9.0,
    attack: 0.09,
    release: 0.3,
    vibrato: (5.4, 6.0, 0.1),
    ..LASTING
};
const PAD: Tone = Tone {
    players: 3,
    spread: 11.0,
    attack: 0.35,
    release: 0.9,
    vibrato: (4.5, 4.0, 0.3),
    ..LASTING
};
const FLUTE: Tone = Tone {
    wave: Wave::Flute,
    level: 0.8,
    attack: 0.04,
    release: 0.12,
    vibrato: (5.0, 9.0, 0.35),
    tremble: (5.0, 0.08),
    breath: 0.05,
    ..LASTING
};
const REED: Tone = Tone {
    wave: Wave::DoubleReed,
    level: 0.8,
    attack: 0.035,
    release: 0.09,
    vibrato: (5.3, 8.0, 0.3),
    ..LASTING
};
const HARP: Strike = Strike {
    partials: Partials::String(12, 1.5, 0.35, 0.0),
    level: 1.0,
    ring: 2.8,
    release: 0.9,
    knock: 0.03,
};
const GLOCKENSPIEL: Strike = Strike {
    partials: Partials::Body(&[
        (1.0, 1.0, 1.0),
        (2.76, 0.45, 0.45),
        (5.4, 0.25, 0.2),
        (8.93, 0.1, 0.1),
    ]),
    level: 0.8,
    ring: 2.4,
    release: 1.4,
    knock: 0.03,
};
const CRYSTAL: Strike = Strike {
    partials: Partials::Body(&[
        (1.0, 1.0, 1.0),
        (2.0, 0.4, 0.8),
        (3.01, 0.35, 0.6),
        (4.1, 0.3, 0.5),
        (6.2, 0.15, 0.3),
    ]),
    level: 0.7,
    ring: 3.0,
    release: 1.5,
    knock: 0.0,
};
const TAIKO: Strike = Strike {
    partials: Partials::Body(&[
        (1.0, 1.0, 1.0),
        (1.59, 0.55, 0.6),
        (2.14, 0.35, 0.45),
        (2.65, 0.2, 0.3),
    ]),
    level: 1.5,
    ring: 0.8,
    release: 0.8,
    knock: 0.35,
};

/// The settings of an instrument of General MIDI, counted from 0.
fn patch(program: u8) -> Patch {
    let tone = |t: Tone| Patch { tone: Some(t), strike: None };
    let strike = |s: Strike| Patch { tone: None, strike: Some(s) };
    match program {
        // pianos
        0..=7 => strike(Strike {
            partials: Partials::String(14, 1.25, 0.3, 0.0004),
            ring: 5.0,
            release: 0.25,
            knock: 0.06,
            ..HARP
        }),
        // bells and bars
        8 | 9 => strike(GLOCKENSPIEL),
        10 => strike(Strike { ring: 1.8, level: 0.7, ..CRYSTAL }),
        12 | 13 | 108 => strike(Strike {
            partials: Partials::Body(&[(1.0, 1.0, 1.0), (3.93, 0.35, 0.3), (9.2, 0.12, 0.12)]),
            level: 1.2,
            ring: 0.7,
            release: 0.7,
            knock: 0.12,
        }),
        11 | 14 | 15 => strike(Strike {
            // the note that is heard is the one below the second partial
            partials: Partials::Body(&[
                (0.5, 0.25, 1.2),
                (1.0, 0.6, 1.0),
                (1.19, 0.35, 0.7),
                (1.5, 0.35, 0.6),
                (2.0, 0.6, 0.8),
                (2.74, 0.35, 0.45),
                (3.76, 0.2, 0.3),
                (5.1, 0.12, 0.2),
            ]),
            level: 0.8,
            ring: 6.0,
            release: 2.5,
            knock: 0.04,
        }),
        // organs, accordions
        16..=23 => tone(Tone { wave: Wave::Glass, attack: 0.01, sustain: 1.0, ..LASTING }),
        // guitars and other plucked strings
        24..=31 => strike(Strike {
            partials: Partials::String(14, 1.1, 0.3, 0.0001),
            level: 0.75,
            ring: 3.2,
            release: 0.3,
            ..HARP
        }),
        104..=106 => strike(Strike {
            partials: Partials::String(14, 0.9, 0.3, 0.0002),
            ring: 2.2,
            release: 0.4,
            ..HARP
        }),
        107 => strike(Strike {
            partials: Partials::String(16, 0.85, 0.28, 0.0002),
            ring: 2.4,
            release: 0.7,
            knock: 0.09,
            level: 0.55,
        }),
        // basses
        32..=37 => strike(Strike {
            partials: Partials::String(10, 1.4, 0.4, 0.0),
            level: 1.3,
            ring: 2.5,
            release: 0.15,
            ..HARP
        }),
        38 | 39 => tone(Tone {
            wave: Wave::Bass,
            level: 1.2,
            players: 2,
            spread: 5.0,
            attack: 0.006,
            decay: 0.6,
            sustain: 0.45,
            release: 0.12,
            ..LASTING
        }),
        // strings
        40..=43 | 110 => tone(Tone {
            players: 1,
            spread: 0.0,
            attack: 0.06,
            release: 0.15,
            vibrato: (5.8, 14.0, 0.25),
            level: 0.8,
            ..STRINGS
        }),
        44 => tone(Tone { tremble: (11.5, 0.55), attack: 0.03, ..STRINGS }),
        45 => strike(Strike {
            partials: Partials::String(9, 1.2, 0.5, 0.0),
            level: 1.2,
            ring: 0.6,
            release: 0.4,
            knock: 0.08,
        }),
        46 => strike(HARP),
        47 | 116..=118 => strike(TAIKO),
        48 | 55 => tone(STRINGS),
        49 => tone(Tone { attack: 0.2, release: 0.45, ..STRINGS }),
        50 | 51 => {
            tone(Tone { wave: Wave::Bright, level: 0.8, attack: 0.15, release: 0.5, ..STRINGS })
        }
        // voices
        52..=54 | 85 | 91 => tone(Tone {
            wave: Wave::Voices,
            players: 3,
            spread: 14.0,
            attack: 0.14,
            release: 0.35,
            vibrato: (5.0, 13.0, 0.2),
            breath: 0.025,
            ..LASTING
        }),
        // brass
        56..=59 | 61..=67 => tone(Tone { wave: Wave::Bright, attack: 0.03, level: 0.8, ..LASTING }),
        60 => tone(Tone {
            wave: Wave::Horn,
            players: 2,
            spread: 4.0,
            attack: 0.055,
            decay: 0.25,
            sustain: 0.8,
            release: 0.16,
            vibrato: (4.8, 4.0, 0.5),
            ..LASTING
        }),
        // reeds and pipes
        68 | 69 | 109 | 111 => tone(REED),
        70 => tone(Tone { level: 0.95, vibrato: (5.0, 5.0, 0.4), ..REED }),
        71 => tone(Tone { wave: Wave::Clarinet, vibrato: (5.0, 3.0, 0.5), breath: 0.01, ..REED }),
        72 => tone(Tone { level: 0.75, breath: 0.03, ..FLUTE }),
        73 | 74 | 78 | 79 => tone(FLUTE),
        75 | 76 => tone(Tone { breath: 0.22, attack: 0.03, sustain: 0.75, ..FLUTE }),
        77 => tone(Tone { breath: 0.18, attack: 0.05, vibrato: (4.6, 20.0, 0.4), ..FLUTE }),
        // leads and pads
        82 => tone(Tone { players: 2, spread: 6.0, breath: 0.12, ..FLUTE }),
        80 | 81 | 83 | 84 | 86 | 87 => tone(Tone {
            wave: Wave::Bright,
            attack: 0.01,
            players: 2,
            spread: 7.0,
            level: 0.7,
            ..LASTING
        }),
        88 => Patch {
            tone: Some(Tone { level: 0.5, ..PAD }),
            strike: Some(Strike { level: 0.45, ..CRYSTAL }),
        },
        89 => tone(PAD),
        90 | 93 => tone(Tone { wave: Wave::Bright, level: 0.8, attack: 0.1, ..PAD }),
        92 | 94 | 101 | 102 => tone(Tone { wave: Wave::Glass, ..PAD }),
        95 => {
            tone(Tone { wave: Wave::Bright, level: 0.75, attack: 0.9, tremble: (0.4, 0.25), ..PAD })
        }
        96 | 98 => strike(CRYSTAL),
        97 => tone(Tone { wave: Wave::Strings, level: 0.8, attack: 0.5, spread: 16.0, ..PAD }),
        99 | 100 => Patch {
            tone: Some(Tone { wave: Wave::Voices, level: 0.4, attack: 0.12, ..PAD }),
            strike: Some(Strike { level: 0.7, ring: 2.5, ..CRYSTAL }),
        },
        103 => {
            tone(Tone { wave: Wave::Glass, level: 0.8, attack: 0.1, tremble: (5.5, 0.35), ..PAD })
        }
        112..=115 => strike(Strike { ring: 0.8, ..GLOCKENSPIEL }),
        // a cymbal backwards, and noises
        _ => tone(Tone { level: 0.0, breath: 0.5, attack: 1.4, release: 0.05, ..LASTING }),
    }
}

/// A drum: rings and noise.
#[derive(Debug, Clone, Copy)]
struct Drum {
    /// Hertz and level of the tones; Hertz are higher at the start by `bend`.
    tones: &'static [(f32, f32)],
    bend: f32,
    /// Seconds until 60 dB down.
    ring: f32,
    /// Centre, width relative to it, level and seconds of the noise.
    noise: (f32, f32, f32, f32),
    /// 0 left to 1 right.
    side: f32,
}

const METAL: &[(f32, f32)] = &[
    (3170.0, 0.10),
    (4210.0, 0.09),
    (5430.0, 0.08),
    (6790.0, 0.07),
    (8370.0, 0.05),
    (9950.0, 0.04),
];

/// The drums of General MIDI; keys without a drum are silent.
fn drum(key: u8) -> Option<Drum> {
    let skin = |tones, bend, ring, noise, side| Some(Drum { tones, bend, ring, noise, side });
    let metal = |ring, level, side| {
        Some(Drum { tones: METAL, bend: 0.0, ring, noise: (8200.0, 0.9, level, ring * 0.7), side })
    };
    match key {
        35 | 36 => skin(&[(52.0, 1.5), (90.0, 0.25)], 1.6, 0.5, (1200.0, 1.0, 0.15, 0.05), 0.5),
        37 => skin(&[(820.0, 0.35), (1680.0, 0.3)], 0.0, 0.09, (2500.0, 1.0, 0.5, 0.06), 0.45),
        38 | 40 => skin(&[(185.0, 0.55), (330.0, 0.3)], 0.25, 0.25, (3200.0, 1.6, 0.9, 0.3), 0.5),
        39 => skin(&[], 0.0, 0.1, (1300.0, 0.9, 1.0, 0.2), 0.5),
        41 => skin(&[(80.0, 1.0), (128.0, 0.4)], 0.35, 0.8, (700.0, 1.2, 0.2, 0.08), 0.75),
        43 => skin(&[(95.0, 1.0), (151.0, 0.4)], 0.35, 0.75, (750.0, 1.2, 0.2, 0.08), 0.68),
        45 => skin(&[(113.0, 1.0), (180.0, 0.4)], 0.35, 0.7, (800.0, 1.2, 0.2, 0.08), 0.6),
        47 => skin(&[(134.0, 1.0), (214.0, 0.4)], 0.35, 0.65, (900.0, 1.2, 0.2, 0.08), 0.5),
        48 => skin(&[(160.0, 1.0), (255.0, 0.4)], 0.35, 0.6, (1000.0, 1.2, 0.2, 0.08), 0.42),
        50 => skin(&[(190.0, 1.0), (303.0, 0.4)], 0.35, 0.55, (1100.0, 1.2, 0.2, 0.08), 0.35),
        42 | 44 => metal(0.09, 0.7, 0.6),
        46 => metal(0.7, 0.6, 0.6),
        49 => metal(2.6, 0.8, 0.35),
        57 => metal(2.2, 0.8, 0.65),
        52 => metal(1.7, 0.9, 0.35),
        55 => metal(0.9, 0.8, 0.45),
        51 | 59 => skin(
            &[(3400.0, 0.12), (5150.0, 0.14), (7300.0, 0.1)],
            0.0,
            1.5,
            (9000.0, 0.7, 0.22, 0.9),
            0.65,
        ),
        53 => skin(
            &[(1050.0, 0.2), (2480.0, 0.25), (4120.0, 0.12)],
            0.0,
            1.6,
            (9000.0, 0.6, 0.1, 0.5),
            0.65,
        ),
        54 => skin(&[(6100.0, 0.08), (8300.0, 0.08)], 0.0, 0.2, (9000.0, 0.5, 0.7, 0.2), 0.4),
        56 => skin(&[(560.0, 0.4), (845.0, 0.35)], 0.0, 0.3, (3000.0, 1.0, 0.05, 0.03), 0.4),
        60 => skin(&[(420.0, 0.9), (690.0, 0.2)], 0.12, 0.2, (1800.0, 1.0, 0.2, 0.03), 0.62),
        61 => skin(&[(300.0, 0.9), (490.0, 0.2)], 0.12, 0.25, (1500.0, 1.0, 0.2, 0.03), 0.62),
        62 => skin(&[(345.0, 0.8), (570.0, 0.2)], 0.1, 0.12, (1500.0, 1.0, 0.35, 0.04), 0.38),
        63 => skin(&[(310.0, 0.9), (500.0, 0.2)], 0.1, 0.4, (1400.0, 1.0, 0.2, 0.03), 0.38),
        64 => skin(&[(205.0, 1.0), (330.0, 0.2)], 0.1, 0.45, (1100.0, 1.0, 0.2, 0.03), 0.38),
        65 | 66 => skin(&[(480.0, 0.7), (760.0, 0.3)], 0.05, 0.4, (3000.0, 1.2, 0.2, 0.05), 0.35),
        69 | 70 | 82 => skin(&[], 0.0, 0.1, (6500.0, 0.8, 0.7, 0.1), 0.6),
        75..=77 => skin(&[(1700.0, 0.5), (2600.0, 0.15)], 0.0, 0.1, (3000.0, 1.0, 0.1, 0.02), 0.6),
        80 => skin(&[(4060.0, 0.25), (6720.0, 0.15)], 0.0, 0.15, (9000.0, 0.5, 0.05, 0.02), 0.6),
        81 => skin(
            &[(4060.0, 0.22), (6720.0, 0.14), (9800.0, 0.08)],
            0.0,
            1.8,
            (9000.0, 0.5, 0.05, 0.02),
            0.6,
        ),
        83 => skin(
            &[(5300.0, 0.08), (7150.0, 0.08), (8900.0, 0.06)],
            0.0,
            0.35,
            (8000.0, 0.4, 0.45, 0.25),
            0.4,
        ),
        84 => skin(
            &[(2900.0, 0.1), (3800.0, 0.1), (4900.0, 0.1), (6200.0, 0.08), (7900.0, 0.06)],
            0.0,
            2.2,
            (8000.0, 0.4, 0.05, 0.1),
            0.3,
        ),
        86 => skin(&[(78.0, 1.2), (124.0, 0.3)], 0.2, 0.25, (600.0, 1.2, 0.25, 0.05), 0.5),
        87 => skin(&[(72.0, 1.3), (115.0, 0.35)], 0.2, 1.1, (600.0, 1.2, 0.2, 0.05), 0.5),
        _ => None,
    }
}

/// Factor per frame that makes something fade by 60 dB within `seconds`.
fn fade(seconds: f32, rate: f32) -> f32 {
    0.001f32.powf(1.0 / (seconds.max(0.001) * rate))
}

/// Noise, the same at every start.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / (u32::MAX / 2) as f32 - 1.0
    }
}

/// Lets the parts of a noise around a frequency through.
#[derive(Clone, Copy, Default)]
struct Band {
    a: [f32; 3],
    state: [f32; 2],
}

impl Band {
    fn new(hz: f32, width: f32, rate: f32) -> Self {
        let g = (PI * hz.min(0.45 * rate) / rate).tan();
        let k = width.max(0.05);
        let a = 1.0 / (1.0 + g * (g + k));
        Self { a: [a, g * a, k], state: [0.0; 2] }
    }

    fn next(&mut self, x: f32) -> f32 {
        let [a1, a2, k] = self.a;
        let band = a1 * self.state[0] + a2 * (x - self.state[1]);
        let low = self.state[1] + a2 / a1 * band;
        self.state = [2.0 * band - self.state[0], 2.0 * low - self.state[1]];
        band * k
    }
}

/// A fading sine: a pointer that is turned and shortened every frame.
#[derive(Clone, Copy)]
struct Partial {
    /// Hertz without the bend.
    hz: f32,
    at: [f32; 2],
    turn: [f32; 2],
    fade: f32,
}

impl Partial {
    fn new(hz: f32, level: f32, seconds: f32, rate: f32) -> Self {
        let mut p = Self { hz, at: [level, 0.0], turn: [0.0; 2], fade: fade(seconds, rate) };
        p.tune(1.0, rate);
        p
    }

    fn tune(&mut self, bend: f32, rate: f32) {
        let (sin, cos) = (TAU * self.hz * bend / rate).sin_cos();
        self.turn = [cos * self.fade, sin * self.fade];
    }

    #[inline]
    fn next(&mut self) -> f32 {
        let ([x, y], [c, s]) = (self.at, self.turn);
        self.at = [x * c - y * s, x * s + y * c];
        self.at[1]
    }

    fn size(&self) -> f32 {
        self.at[0].abs() + self.at[1].abs()
    }
}

/// A running tone.
struct Sounding {
    tone: Tone,
    table: Arc<[f32]>,
    /// Hertz without bend and vibrato.
    hz: f32,
    phases: [f32; 3],
    steps: [f32; 3],
    /// Loudness, and factor of the tremble.
    level: f32,
    tremble: f32,
    attacking: bool,
    breath: Band,
}

/// The strike's partials, or a drum.
#[derive(Default)]
struct Ringing {
    partials: Vec<Partial>,
    /// How much higher the drum starts, and how quickly that goes away.
    drop: f32,
    release: f32,
}

struct Knock {
    band: Band,
    level: f32,
    fade: f32,
}

struct Voice {
    channel: u8,
    note: u8,
    gain: f32,
    age: usize,
    held: bool,
    released: bool,
    tone: Option<Sounding>,
    ring: Ringing,
    knock: Option<Knock>,
    /// 0 left to 1 right, for drums.
    side: Option<f32>,
}

/// Loudness on both sides and in the room.
#[derive(Clone, Copy, Default)]
struct Place {
    left: f32,
    right: f32,
    room: f32,
}

impl Place {
    fn new(c: &Channel, side: Option<f32>) -> Self {
        let level = |v: u8| (v as f32 / 127.0).powi(2);
        let gain = GAIN * level(c.volume) * level(c.expression);
        let side = side.map_or(c.side(), |s| (s + c.side() - 0.5).clamp(0.0, 1.0));
        let (right, left) = (side * PI / 2.0).sin_cos();
        // a third of full reverb is much already
        Self { left: left * gain, right: right * gain, room: c.reverb as f32 / 127.0 * gain * 0.5 }
    }
}

impl Voice {
    fn bend(&mut self, semitones: f32, rate: f32) {
        let factor = 2f32.powf(semitones / 12.0);
        self.ring.partials.iter_mut().for_each(|p| p.tune(factor, rate));
    }

    fn release(&mut self, bend: f32, rate: f32) {
        self.released = true;
        if let Some(t) = &mut self.tone {
            t.attacking = false;
        }
        if self.side.is_none() {
            let faster = fade(self.ring.release, rate);
            self.ring.partials.iter_mut().for_each(|p| p.fade = p.fade.min(faster));
            self.bend(bend, rate);
        }
    }

    /// Vibrato, tremble and sliding, every [`CONTROL`] frames.
    fn control(&mut self, bend: f32, rate: f32) {
        let time = self.age as f32 / rate;
        if let Some(t) = &mut self.tone {
            let (hz, cents, delay) = t.tone.vibrato;
            let there = (time / delay.max(0.001)).min(1.0).powi(2);
            for (i, step) in t.steps.iter_mut().enumerate() {
                let turn = time * (hz + 0.37 * i as f32) + 0.31 * i as f32;
                let apart = t.tone.spread * (i as f32 - (t.tone.players - 1) as f32 / 2.0);
                let cents = apart + cents * there * (TAU * turn).sin() + 100.0 * bend;
                *step = t.hz * 2f32.powf(cents / 1200.0) / rate;
            }
            let (hz, depth) = t.tone.tremble;
            t.tremble = 1.0 - depth * (0.5 - 0.5 * (TAU * time * hz).cos());
        }
        if self.ring.drop > 0.001 {
            let factor = 1.0 + self.ring.drop * (-time * 45.0).exp();
            self.ring.partials.iter_mut().for_each(|p| p.tune(factor, rate));
            if time > 0.2 {
                self.ring.drop = 0.0;
            }
        }
    }

    fn render(
        &mut self,
        out: &mut [f32],
        room: &mut [f32],
        place: Place,
        noise: &mut Noise,
        rate: f32,
    ) {
        let Place { left, right, room: send } = place;
        let one = if self.released { 1.0 } else { 0.0 };
        for (frame, room) in out.chunks_exact_mut(2).zip(room) {
            let (mut a, mut b) = (0.0, 0.0);
            if let Some(t) = &mut self.tone {
                let set = &t.tone;
                if one > 0.0 {
                    t.level *= 1.0 - 4.0 / (set.release * rate).max(4.0);
                } else if t.attacking {
                    t.level += 1.0 / (set.attack * rate).max(1.0);
                    t.attacking = t.level < 1.0;
                } else {
                    t.level += (set.sustain - t.level) * (3.0 / (set.decay * rate));
                }
                let loud = t.level * t.tremble;
                let mut players = [0.0; 3];
                for i in 0..set.players {
                    let at = t.phases[i] * TABLE as f32;
                    let whole = at as usize;
                    let (x, y) = (t.table[whole % TABLE], t.table[(whole + 1) % TABLE]);
                    players[i] = x + (y - x) * (at - whole as f32);
                    let next = t.phases[i] + t.steps[i];
                    t.phases[i] = next - next as u32 as f32;
                }
                // the players sit a little apart
                let wind = if set.breath > 0.0 {
                    t.breath.next(noise.next()) * set.breath * 2.0
                } else {
                    0.0
                };
                let [p, q, r] = players.map(|v| v * set.level);
                match set.players {
                    1 => (a, b) = (p, p),
                    2 => (a, b) = (0.8 * p + 0.4 * q, 0.4 * p + 0.8 * q),
                    _ => (a, b) = (0.7 * p + 0.5 * q + 0.2 * r, 0.2 * p + 0.5 * q + 0.7 * r),
                }
                (a, b) = ((a + wind) * loud, (b + wind) * loud);
            }
            let mut struck: f32 = self.ring.partials.iter_mut().map(Partial::next).sum();
            if let Some(k) = &mut self.knock {
                struck += k.band.next(noise.next()) * k.level;
                k.level *= k.fade;
            }
            (a, b) = ((a + struck) * self.gain, (b + struck) * self.gain);
            frame[0] += a * left;
            frame[1] += b * right;
            *room += (a + b) * send;
        }
        self.age += out.len() / 2;
        // what cannot be heard any more only costs time, a lot when it gets tiny
        self.ring.partials.retain(|p| p.size() > SILENT);
        self.knock.take_if(|k| k.level < SILENT);
    }

    fn is_silent(&self) -> bool {
        let tone = self.tone.as_ref();
        tone.is_none_or(|t| t.level < 0.001 && !t.attacking)
            && self.knock.is_none()
            && self.ring.partials.is_empty()
    }
}

/// A room: four delays that feed one another and get duller each time.
struct Room {
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    dull: [f32; 4],
    energy: f32,
}

impl Room {
    fn new(rate: f32) -> Self {
        let line = |ms: f32| vec![0.0; (ms / 1000.0 * rate) as usize + 1];
        Self {
            lines: [line(31.3), line(37.9), line(42.7), line(49.1)],
            at: [0; 4],
            dull: [0.0; 4],
            energy: 0.0,
        }
    }

    fn render(&mut self, input: &[f32], out: &mut [f32]) {
        const BACK: f32 = 0.8;
        self.energy *= 0.5;
        for (frame, &x) in out.chunks_exact_mut(2).zip(input) {
            let mut v = [0.0; 4];
            for i in 0..4 {
                self.dull[i] += 0.55 * (self.lines[i][self.at[i]] - self.dull[i]);
                v[i] = self.dull[i];
            }
            let half = (v[0] + v[1] + v[2] + v[3]) / 2.0;
            for i in 0..4 {
                self.lines[i][self.at[i]] = x + BACK * (v[i] - half);
                self.at[i] = (self.at[i] + 1) % self.lines[i].len();
            }
            frame[0] += v[0] - v[2];
            frame[1] += v[1] - v[3];
            self.energy = self.energy.max(half.abs()).max(v[0].abs()).max(x.abs());
        }
        if self.energy < SILENT / 10.0 && self.energy > 0.0 {
            self.lines.iter_mut().for_each(|l| l.fill(0.0));
            self.dull = [0.0; 4];
            self.energy = 0.0;
        }
    }
}

pub struct Synth {
    rate: f32,
    channels: [Channel; 16],
    voices: Vec<Voice>,
    tables: HashMap<(Wave, u8), Arc<[f32]>>,
    noise: Noise,
    room: Room,
    send: Vec<f32>,
}

impl Synth {
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1000) as f32;
        Self {
            rate,
            channels: [Channel::default(); 16],
            voices: Vec::new(),
            tables: HashMap::new(),
            noise: Noise(0x9E37_79B9),
            room: Room::new(rate),
            send: Vec::new(),
        }
    }

    pub fn event(&mut self, e: Event) {
        let rate = self.rate;
        match e {
            Event::On { channel, note, velocity } => self.on(channel & 15, note, velocity),
            Event::Off { channel, note } => {
                let c = self.channels[channel as usize & 15];
                let mut voices = self.voices.iter_mut();
                let voice = voices
                    .find(|v| (v.channel, v.note) == (channel, note) && !v.released && !v.held);
                match voice {
                    Some(v) if c.pedal => v.held = true,
                    Some(v) => v.release(c.bend, rate),
                    None => {}
                }
            }
            Event::Program { channel, program } => {
                self.channels[channel as usize & 15].program = program;
            }
            Event::Control { channel, number, value } => {
                let c = &mut self.channels[channel as usize & 15];
                c.control(number, value);
                let c = *c;
                for v in self.voices.iter_mut().filter(|v| v.channel == channel) {
                    if matches!(number, 120 | 123) || (v.held && !c.pedal) {
                        v.release(c.bend, rate);
                    }
                }
            }
            Event::Bend { channel, value } => {
                let c = &mut self.channels[channel as usize & 15];
                c.bend = value as f32 / 4096.0;
                let bend = c.bend;
                let voices = self.voices.iter_mut();
                voices.filter(|v| v.channel == channel).for_each(|v| v.bend(bend, rate));
            }
        }
    }

    fn on(&mut self, channel: u8, note: u8, velocity: u8) {
        let rate = self.rate;
        if self.voices.len() >= MOST_VOICES {
            // the oldest one that is fading already, else the oldest
            let i = self.voices.iter().position(|v| v.released).unwrap_or(0);
            self.voices.remove(i);
        }
        let mut voice = Voice {
            channel,
            note,
            gain: (velocity as f32 / 127.0).powf(1.5),
            age: 0,
            held: false,
            released: false,
            tone: None,
            ring: Ringing::default(),
            knock: None,
            side: None,
        };
        let below = 0.45 * rate;
        if channel == DRUMS {
            let Some(d) = drum(note) else { return };
            voice.gain *= DRUM_LEVEL;
            let tones = d.tones.iter().filter(|t| t.0 < below);
            voice.ring.partials =
                tones.map(|&(hz, level)| Partial::new(hz, level, d.ring, rate)).collect();
            voice.ring.drop = d.bend;
            let (hz, width, level, seconds) = d.noise;
            voice.knock =
                Some(Knock { band: Band::new(hz, width, rate), level, fade: fade(seconds, rate) });
            voice.side = Some(d.side);
            self.voices.push(voice);
            return;
        }
        let set = self.channels[channel as usize];
        let patch = patch(set.program);
        let hz = hertz(note as f32);
        if let Some(tone) = patch.tone {
            let octave = note / 12;
            let table = self.tables.entry((tone.wave, octave));
            let table = table.or_insert_with(|| tone.wave.table(octave, rate)).clone();
            voice.tone = Some(Sounding {
                tone,
                table,
                hz,
                phases: [0.0, 0.37, 0.71],
                steps: [0.0; 3],
                level: 0.0,
                tremble: 1.0,
                attacking: true,
                breath: Band::new((2.0 * hz).clamp(900.0, 5000.0), 0.8, rate),
            });
        }
        if let Some(s) = patch.strike {
            let ring = s.ring * (261.6 / hz).sqrt().clamp(0.3, 2.0);
            let mut add = |ratio: f32, level: f32, seconds: f32| {
                if hz * ratio < below {
                    // turned round in pairs, so that they do not all push the same way
                    let level = if voice.ring.partials.len() % 4 < 2 { level } else { -level };
                    let p = Partial::new(hz * ratio, level * s.level * 0.6, seconds, rate);
                    voice.ring.partials.push(p);
                }
            };
            match s.partials {
                Partials::String(count, slope, damping, stiff) => {
                    for n in (1..=count).map(|n| n as f32) {
                        let ratio = n * (1.0 + stiff * n * n).sqrt() / (1.0 + stiff).sqrt();
                        // plucked at a seventh of its length
                        let level = (PI * n / 7.0).sin().abs() / (PI / 7.0).sin() / n.powf(slope);
                        add(ratio, level * 0.6, ring / (1.0 + damping * (n - 1.0)));
                    }
                }
                Partials::Body(list) => {
                    list.iter().for_each(|&(ratio, level, time)| add(ratio, level, ring * time));
                }
            }
            voice.ring.release = s.release;
            voice.knock = Some(Knock {
                band: Band::new((4.0 * hz).clamp(400.0, 5000.0), 1.2, rate),
                level: s.knock * s.level * 2.0,
                fade: fade(0.05, rate),
            });
            if set.bend != 0.0 {
                voice.bend(set.bend, rate);
            }
        }
        self.voices.push(voice);
    }

    /// Adds the next stereo frames to `out`.
    pub fn render(&mut self, out: &mut [f32]) {
        for part in out.chunks_mut(2 * CONTROL) {
            let mut send = std::mem::take(&mut self.send);
            send.clear();
            send.resize(part.len() / 2, 0.0);
            for v in &mut self.voices {
                let c = &self.channels[v.channel as usize];
                v.control(c.bend, self.rate);
                v.render(part, &mut send, Place::new(c, v.side), &mut self.noise, self.rate);
            }
            self.room.render(&send, part);
            self.send = send;
            self.voices.retain(|v| !v.is_silent());
        }
    }

    pub fn is_silent(&self) -> bool {
        self.voices.is_empty() && self.room.energy < SILENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spectrum::{level_at, loudest_near, peak, rms};

    const RATE: u32 = 32000;

    fn play(program: u8, channel: u8, note: u8, frames: usize) -> Vec<f32> {
        let mut s = Synth::new(RATE);
        s.event(Event::Program { channel, program });
        s.event(Event::On { channel, note, velocity: 100 });
        left(&mut s, frames)
    }

    fn left(s: &mut Synth, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; 2 * frames];
        s.render(&mut out);
        out.iter().step_by(2).copied().collect()
    }

    #[test]
    fn every_instrument_plays_its_note() {
        for program in 0..=127 {
            let x = play(program, 0, 69, 32768);
            assert!(x.iter().all(|v| v.is_finite()));
            assert!(rms(&x) > 0.001 && peak(&x) < 0.9, "{program}: {} {}", rms(&x), peak(&x));
            if patch(program).tone.is_some_and(|t| t.level == 0.0) {
                continue; // noise
            }
            // vibrato and several players make a band instead of a line
            let found = loudest_near(&x, RATE as f32, 440.0);
            assert!((found / 440.0 - 1.0).abs() < 0.012, "{program}: {found}");
            let beside = level_at(&x, RATE as f32, 440.0 * 1.19);
            let here = level_at(&x, RATE as f32, found);
            assert!(here > 3.0 * beside || matches!(program, 11 | 14 | 15), "{program}");
        }
    }

    #[test]
    fn notes_have_the_right_pitch() {
        for program in [46, 45, 9, 107] {
            for note in [45, 60, 81] {
                let x = play(program, 3, note, 16384);
                let want = hertz(note as f32);
                let found = loudest_near(&x, RATE as f32, want);
                // short low notes have broad lines
                let off = (found - want).abs();
                assert!(off < 0.8 || off < 0.003 * want, "{program} {note}: {found} {want}");
            }
        }
    }

    #[test]
    fn drums_sound_and_end() {
        let used = [36, 37].into_iter().chain(40..=55).chain([57]).chain(59..=64);
        for key in used.chain([81, 83, 84, 86, 87]) {
            let mut s = Synth::new(RATE);
            s.event(Event::On { channel: DRUMS, note: key, velocity: 110 });
            let x = left(&mut s, 3200);
            assert!(peak(&x) > 0.01 && peak(&x) < 0.9, "{key}: {}", peak(&x));
            left(&mut s, 8 * RATE as usize);
            assert!(s.is_silent(), "{key}");
        }
    }

    #[test]
    fn keys_pedal_and_volume() {
        let mut s = Synth::new(RATE);
        s.event(Event::Program { channel: 0, program: 48 });
        s.event(Event::Control { channel: 0, number: 64, value: 127 });
        s.event(Event::On { channel: 0, note: 60, velocity: 100 });
        s.event(Event::Off { channel: 0, note: 60 });
        left(&mut s, RATE as usize);
        let loud = rms(&left(&mut s, RATE as usize));
        assert!(loud > 0.01, "the pedal holds the note");
        s.event(Event::Control { channel: 0, number: 7, value: 50 });
        left(&mut s, RATE as usize);
        let half = rms(&left(&mut s, RATE as usize)) / loud;
        assert!((half - 0.25).abs() < 0.06, "{half}");
        s.event(Event::Control { channel: 0, number: 64, value: 0 });
        left(&mut s, 4 * RATE as usize);
        assert!(s.is_silent());
        // so short that the tone is still beginning
        s.event(Event::Program { channel: 0, program: 95 });
        s.event(Event::On { channel: 0, note: 60, velocity: 100 });
        left(&mut s, 1000);
        s.event(Event::Off { channel: 0, note: 60 });
        left(&mut s, 5 * RATE as usize);
        assert!(s.is_silent());
        // no more voices than allowed
        (0..200).for_each(|i| s.event(Event::On { channel: 0, note: 30 + i % 60, velocity: 1 }));
        assert_eq!(s.voices.len(), MOST_VOICES);
    }
}
