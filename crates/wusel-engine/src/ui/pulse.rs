//! The numbers in the upper right corner of a match (`crate::pulse`): one line, small and white.

use super::Ui;
use crate::objects::SpriteCache;
use crate::pulse::Pulse;
use crate::sprite::Batch;
use crate::text::{AROUND, Align, ROW};

/// The white letters with a shadow, a little smaller than they are.
const LETTERS: u8 = ROW;
/// Dark on all sides, too: whatever lies below them, rock and snow as well, they can be read.
const SIDES: [[f32; 2]; 8] = [[-1.0, -1.0], [0.0, -1.0], [1.0, -1.0], [-1.0, 0.0], [1.0, 0.0], [-1.0, 1.0], [0.0, 1.0], [1.0, 1.0]];
const SIZE: f32 = 13.0 / 15.0;
pub(super) const HIGH: f32 = 18.0;
/// Between two numbers, and to the edge of the window.
const GAP: f32 = 12.0;
const SIDE: f32 = 6.0;

/// Where each of them stands that is so wide: the first in the corner, the others beside it as far
/// as there is room.
fn places(wide: &[f32], left: f32, right: f32) -> Vec<f32> {
    let mut end = right - SIDE;
    let places = wide.iter().map(|w| {
        let x = end - w.ceil();
        end = x - GAP;
        x
    });
    places.enumerate().take_while(|(n, x)| *n == 0 || *x >= left).map(|p| p.1).collect()
}

impl Ui {
    /// What stands there now.
    fn pulse_shown(&self) -> Vec<String> {
        if self.pulse_hidden {
            return Vec::new();
        }
        // (a bar in this corner may have the time with it, or the one in the middle)
        let twice = self.bar_tells_time || self.glance.has_clock() && !self.script.clock_off;
        let time = self.pulse.time.clone().filter(|_| !twice);
        Pulse { time, ..self.pulse.clone() }.lines()
    }

    /// How much of the corner they take.
    pub(super) fn pulse_height(&self) -> f32 {
        if self.pulse_shown().is_empty() { 0.0 } else { HIGH }
    }

    /// They tell the time, so that no other clock has to.
    pub(super) fn pulse_tells_time(&self) -> bool {
        !self.pulse_hidden && self.pulse.time.is_some()
    }

    pub(super) fn draw_pulse(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch) {
        let shown = self.pulse_shown();
        let wide: Vec<f32> = shown.iter().map(|s| self.text.line_width(s, LETTERS) * SIZE).collect();
        let (right, y) = (self.corner_right(), self.glance.height());
        let left = super::edges::WIDTH.max(self.map_shape().w as f32);
        for ((text, x), w) in shown.iter().zip(places(&wide, left, right)).zip(&wide) {
            for ([dx, dy], template) in SIDES.map(|by| (by, AROUND)).into_iter().chain([([0.0, 0.0], LETTERS)]) {
                let rect = [x + dx, y + dy, w.ceil(), HIGH];
                self.text.draw_styled(device, queue, &mut cache.atlas, batch, text, template, rect, Align::Right, true, SIZE, false, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time stands in the corner whatever comes and goes beside it, and nothing lies on the panel.
    #[test]
    fn the_time_stands_still() {
        let first = |wide: &[f32]| places(wide, 210.0, 800.0)[0];
        assert_eq!(first(&[50.0]), 744.0);
        assert_eq!(first(&[50.0]), first(&[50.0, 44.0, 30.0]));
        assert_eq!(places(&[50.0, 44.0, 30.0], 210.0, 800.0), [744.0, 688.0, 646.0]);
        // (a phone held upright)
        assert_eq!(places(&[50.0, 44.0, 30.0], 210.0, 360.0), [304.0, 248.0]);
        assert_eq!(places(&[50.0], 210.0, 230.0).len(), 1);
    }

    /// Once is enough: where the bar at the upper edge has the time, the other numbers stay, and no
    /// other clock comes in its place (with the installed game only).
    #[test]
    fn the_time_is_told_once() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        let some = |s: &str| Some(s.to_owned());
        ui.pulse = Pulse { time: some("0:00:23"), rate: some("60 FPS"), delay: some("40 ms"), speed: None };
        assert_eq!(ui.pulse_shown(), ["0:00:23", "60 FPS", "40 ms"]);
        ui.bar_tells_time = true;
        assert_eq!(ui.pulse_shown(), ["60 FPS", "40 ms"]);
        assert!(ui.pulse_tells_time());
        ui.pulse = Pulse { time: some("0:00:23"), ..Default::default() };
        assert_eq!(ui.pulse_height(), 0.0);
    }
}
