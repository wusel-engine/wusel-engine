//! The little yellow label with a button's name that comes up beside the
//! pointer, in the menus and in a match of Settlers IV: when it shows and
//! how it is drawn.

use crate::sprite::{Atlas, Batch, SpriteRef};
use crate::text::{Align, TextRenderer};
use std::time::{Duration, Instant};

/// How long the pointer rests on a button before its label shows …
const FIRST: Duration = Duration::from_millis(700);
/// … and on the next one while a label is there.
const NEXT: Duration = Duration::from_millis(300);
/// How long the long explanation stays after the pointer has left.
pub const STAYS: Duration = Duration::from_millis(1000);

pub(crate) const FONT: u8 = 8;
/// Height of the label.
pub(crate) const HIGH: f32 = 19.0;
const YELLOW: [u8; 4] = [255, 255, 173, 255];

/// When and where the label of the button under the pointer shows.
#[derive(Debug, Default)]
pub struct Label {
    /// The button, the pointer on it and since when.
    on: Option<(u64, (f32, f32), Instant)>,
    wait: Duration,
    /// Clicked: no label until the pointer is on another button.
    quiet: bool,
    drawn: bool,
}

impl Label {
    /// The pointer moved: it is on the button `on` now.
    pub fn moved(&mut self, on: Option<u64>, at: (f32, f32)) {
        let shown = self.spot().is_some();
        match (&mut self.on, on) {
            // the label stays where it came up
            (Some((old, spot, _)), Some(new)) if *old == new => {
                if !shown {
                    *spot = at;
                }
            }
            _ => {
                self.wait = if shown { NEXT } else { FIRST };
                self.on = on.map(|n| (n, at, Instant::now()));
                (self.quiet, self.drawn) = (false, false);
            }
        }
    }

    pub fn clicked(&mut self) {
        self.quiet = true;
    }

    /// Show it without waiting (pictures without a window).
    pub fn at_once(&mut self) {
        self.wait = Duration::ZERO;
    }

    /// The place of the pointer when the label came up.
    pub fn spot(&self) -> Option<(f32, f32)> {
        let (_, at, since) = self.on?;
        (!self.quiet && since.elapsed() >= self.wait).then_some(at)
    }

    /// Whether a label came up that has not been drawn yet.
    pub fn due(&self) -> bool {
        !self.drawn && self.spot().is_some()
    }

    pub fn drawn(&mut self) {
        self.drawn = true;
    }
}

/// Draw `name` below the pointer at `at`, left of `right`; `k`: scale.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    atlas: &mut Atlas,
    text: &mut TextRenderer,
    batch: &mut Batch,
    white: &SpriteRef,
    name: &str,
    at: (f32, f32),
    right: f32,
    k: f32,
) {
    let w = (text.width(device, queue, atlas, name, FONT) + 4.0).round() * k;
    let (x, y) = (at.0.min(right - w).max(0.0).round(), (at.1 + 18.0 * k).round());
    batch.push_rect(white, [x, y, w, HIGH * k], [0, 0, 0, 255]);
    batch.push_rect(white, [x + k, y + k, w - 2.0 * k, 17.0 * k], YELLOW);
    let r = [x + 2.0 * k, y + k, w, 15.0 * k];
    text.draw_scaled(device, queue, atlas, batch, name, FONT, r, Align::Left, false, k);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_waits_stays_and_goes_with_a_click() {
        let mut l = Label::default();
        l.moved(Some(1), (5.0, 5.0));
        assert_eq!(l.spot(), None);
        l.moved(Some(1), (6.0, 5.0));
        l.at_once();
        assert!(l.due());
        l.drawn();
        l.moved(Some(1), (9.0, 9.0));
        assert_eq!((l.spot(), l.due()), (Some((6.0, 5.0)), false));
        l.clicked();
        assert_eq!(l.spot(), None);
        l.moved(Some(1), (4.0, 4.0));
        assert_eq!(l.spot(), None);
        l.moved(None, (0.0, 0.0));
        l.at_once();
        assert_eq!(l.spot(), None);
    }
}
