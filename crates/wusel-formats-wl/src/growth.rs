// Copyright (C) 2002 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! How well a tree grows on a soil.

use crate::model::{Terrain, TerrainAffinity};

/// The result of [`probability_to_grow`] for a perfect soil.
pub const PRECISION: u32 = 1 << 26;

const HUMIDITY_WEIGHT: f64 = 5.00086642549548;
const FERTILITY_WEIGHT: f64 = 5.292268046607387;
const TEMPERATURE_WEIGHT: f64 = 0.6131300863608306;

/// The chance that a tree survives on a node, 0 to [`PRECISION`], from the
/// six triangles around the node: its own two, the two of its upper left
/// neighbour, the "down" one of its upper right neighbour and the "right" one
/// of its left neighbour. (Their order does not matter.)
///
/// All computers get the same number: the exponential function of the system,
/// which the original uses, may differ in the last digit.
pub fn probability_to_grow(affinity: &TerrainAffinity, around: [&Terrain; 6]) -> u32 {
    let average = |of: fn(&Terrain) -> u32| {
        let sum: u64 = around.iter().map(|t| u64::from(of(t))).sum();
        ((sum + 3) / 6) as u32
    };
    chance(affinity, average(|t| t.fertility), average(|t| t.humidity), average(|t| t.temperature))
}

/// The same for the average soil of a node.
pub fn chance(affinity: &TerrainAffinity, fertility: u32, humidity: u32, temperature: u32) -> u32 {
    // Between 1 and 100 for all affinities that the reader lets through.
    let sigma = 100.0 - f64::from(affinity.pickiness.min(99));
    let part = |preferred: u32, value: u32, weight: f64| {
        let distance = (f64::from(preferred) - f64::from(value)) / (weight * sigma);
        distance * distance
    };
    let sum = part(affinity.fertility, fertility, FERTILITY_WEIGHT)
        + part(affinity.humidity, humidity, HUMIDITY_WEIGHT)
        + part(affinity.temperature, temperature, TEMPERATURE_WEIGHT);
    (exp_minus(sum / 2.0) * f64::from(PRECISION)) as u32
}

/// `e^-x` for `x >= 0`, only with operations that are exact to the last bit
/// everywhere.
fn exp_minus(x: f64) -> f64 {
    // From here on the result is 0 in units of PRECISION.
    if x > 40.0 {
        return 0.0;
    }
    // Halve the argument until the series is short, then square the result.
    let small = x / 1024.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..12 {
        term *= small / f64::from(i);
        sum += term;
    }
    for _ in 0..10 {
        sum *= sum;
    }
    1.0 / sum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terrain(fertility: u32, humidity: u32, temperature: u32) -> Terrain {
        Terrain {
            name: String::new(),
            descname: String::new(),
            kind: crate::model::TerrainKind::Arable,
            valid_resources: Vec::new(),
            default_resource: None,
            dither_layer: 0,
            temperature,
            fertility,
            humidity,
            enhancement: Vec::new(),
            textures: Vec::new(),
            frame_time: 0,
        }
    }

    #[test]
    fn soils() {
        let tree = TerrainAffinity {
            fertility: 600,
            humidity: 400,
            temperature: 290,
            pickiness: 60,
        };
        let good = terrain(600, 400, 290);
        assert_eq!(probability_to_grow(&tree, [&good; 6]), PRECISION);
        // Averages: fertility 550, humidity 450, temperature 285. By hand:
        // (50 / 211.69)^2 + (50 / 200.03)^2 + (5 / 24.525)^2 = 0.15983,
        // e^(-0.15983 / 2) = 0.92319.
        let bad = terrain(500, 500, 280);
        let chance = probability_to_grow(&tree, [&good, &bad, &good, &bad, &good, &bad]);
        let chance = f64::from(chance) / f64::from(PRECISION);
        assert!((chance - 0.92319).abs() < 1e-4, "{chance}");
        let lava = terrain(1, 1, 1000);
        assert_eq!(probability_to_grow(&tree, [&lava; 6]), 0);
    }

    #[test]
    fn exponential_function() {
        for i in 0..4000 {
            let x = f64::from(i) / 100.0;
            let (ours, theirs) = (exp_minus(x), (-x).exp());
            assert!(
                (ours - theirs).abs() <= theirs * 1e-12,
                "{x}: {ours} {theirs}"
            );
        }
        assert_eq!(exp_minus(0.0), 1.0);
    }
}
