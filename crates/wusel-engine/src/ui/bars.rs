// SPDX-License-Identifier: GPL-3.0-or-later

//! What the bars of the panel show on their way to a new value (option `fine_bars`): the rules
//! count in whole numbers, the eye follows better what glides.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// So long the way takes.
const WAY: Duration = Duration::from_millis(250);

struct Bar {
    from: f32,
    to: f32,
    since: Instant,
}

impl Bar {
    fn now(&self, at: Instant) -> f32 {
        let part = at.saturating_duration_since(self.since).as_secs_f32() / WAY.as_secs_f32();
        self.from + (self.to - self.from) * part.min(1.0)
    }
}

/// By container and control.
#[derive(Default)]
pub(super) struct Bars(HashMap<(usize, u16), Bar>);

impl Bars {
    /// The bars of this container belong to somebody else now.
    pub fn forget(&mut self, container: usize) {
        self.0.retain(|k, _| k.0 != container);
    }

    /// What a bar shows that has this value.
    pub fn shown(&mut self, key: (usize, u16), value: f32, at: Instant) -> f32 {
        let bar = self.0.entry(key).or_insert(Bar { from: value, to: value, since: at });
        if bar.to != value {
            *bar = Bar { from: bar.now(at), to: value, since: at };
        }
        bar.now(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_glide() {
        let (mut bars, begin) = (Bars::default(), Instant::now());
        let after = |ms| begin + Duration::from_millis(ms);
        let key = (45, 1427);
        assert_eq!(bars.shown(key, 80.0, begin), 80.0, "at once when it appears");
        assert_eq!(bars.shown(key, 60.0, after(1000)), 80.0);
        assert!((bars.shown(key, 60.0, after(1125)) - 70.0).abs() < 0.1);
        // another value on the way: on from where it is
        assert!((bars.shown(key, 100.0, after(1125)) - 70.0).abs() < 0.1);
        assert_eq!(bars.shown(key, 100.0, after(1400)), 100.0);
        bars.forget(45);
        assert_eq!(bars.shown(key, 10.0, after(1401)), 10.0, "another building");
    }
}
