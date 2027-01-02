//! The numbers in the upper right corner of a match (`crate::pulse`): one line of large letters on the same dark
//! ground as the sign of the peace ([`super::flat`]), also in the look of the original. The time of the match is the
//! brightest. Each has a place of its own that is wide
//! enough for whatever it may say, so that nothing moves when the numbers change. Below it is a line of small
//! letters while something slows the match down, and whoever points at them reads more about that.

use super::Ui;
use super::flat::{self, Letters, Sides, coat};
use crate::objects::SpriteCache;
use crate::pulse::{Brake, By, times};
use crate::sprite::Batch;

/// The letters.
const LETTERS: Letters = (SIZE, true);
/// How large they are here, and those of the peace.
pub(super) const SIZE: f32 = 23.0;
/// How high the ground is.
pub(super) const HIGH: f32 = 32.0;
/// Between two numbers, between two things that belong together, and to the edge of the window.
const GAP: f32 = 18.0;
const NEAR: f32 = 6.0;
const SIDE: f32 = 12.0;

/// The line below: how large its letters are, how high it is with what is free below it, and what is between its two
/// halves.
const SMALL: f32 = 18.0;
/// (and a name in it at least)
const LEAST: u32 = 12;
const LOW: f32 = 22.0;
const BELOW: f32 = 4.0;
const APART: f32 = 14.0;

/// What the label of the pointer calls them ([`crate::label::Label`]).
pub(super) const LABEL: u64 = 1 << 50;
/// The box with more about them: how wide.
const BOX: f32 = 330.0;

/// The same with the widest digits, and with three of them where there may be so many.
pub(super) fn widest(text: &str) -> String {
    text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect()
}

/// What it may become: more digits come at the left, and the rest stays where it is.
fn place_of(text: &str) -> String {
    let digits = |least: usize| "0".repeat(text.chars().filter(char::is_ascii_digit).count().max(least));
    match text.rsplit_once(' ') {
        Some((_, "FPS")) => format!("{} FPS", digits(3)),
        Some((from, "ms)")) if from.starts_with('(') => format!("({} ms)", digits(3)),
        _ if text.contains(':') && text.len() < 8 => "00:00:00".into(),
        _ => widest(text),
    }
}

/// Where each of them ends that is so wide: the first in the corner, the others beside it as far
/// as there is room.
fn places(wide: &[f32], left: f32, right: f32) -> Vec<f32> {
    let mut end = right - SIDE;
    let places = wide.iter().map(|w| {
        let here = end;
        end -= w.ceil() + GAP;
        (here, here - w.ceil())
    });
    places.enumerate().take_while(|(n, (_, from))| *n == 0 || *from >= left).map(|p| p.1.0).collect()
}

/// There is room for only one of several.
fn first_goes(wide: &[f32], left: f32, right: f32) -> bool {
    wide.len() > 1 && places(wide, left, right).len() < 2
}

/// The line below: what it is about, how fast, and why.
fn below(b: Brake) -> ([u8; 3], String, String, String) {
    let (colour, whose) = if b.by == By::Machine { (coat().quiet, tr!("pulse-now")) } else { (coat().notice, tr!("pulse-for-all")) };
    let why = match b.by {
        By::Machine if crate::touch::is_phone() => tr!("pulse-by-device"),
        By::Machine => tr!("pulse-by-machine"),
        By::Us => tr!("pulse-by-us"),
        By::Others => tr!("pulse-by-others"),
    };
    (colour, whose, times(b.reached), why)
}

/// What can be done about it.
fn advice(b: Brake) -> String {
    match b.by {
        By::Machine if crate::touch::is_phone() => tr!("pulse-device-does", speed = times(b.reached).as_str()),
        By::Machine => tr!("pulse-machine-does", speed = times(b.reached).as_str()),
        By::Us => tr!("pulse-us-help"),
        By::Others => tr!("pulse-others-help"),
    }
}

impl Ui {
    /// What stands there now, from the corner on: what may come and go is the farthest from it. What belongs
    /// together is one of them.
    fn pulse_shown(&self) -> Vec<Vec<String>> {
        // (a bar in this corner may have the time with it, or the one in the middle)
        let twice = self.bar_tells_time || self.glance.has_clock() && self.bar_has_time();
        if self.pulse_hidden {
            let time = self.pulse.stays().into_iter().filter(|_| !twice);
            return time.map(|t| vec![t]).collect();
        }
        let p = self.pulse.clone();
        // (its place is there also while it is not known, and is not wider than for three digits)
        let way = p.pace.as_ref().and_then(|p| p.net).map(|ms| ms.map_or("(– ms)".into(), |ms| format!("({} ms)", ms.min(999))));
        let speed = p.pace.map(|p| p.wanted).filter(|s| (s - 1.0).abs() > 0.01).map(|s| vec![tr!("pulse-speed"), times(s)]);
        let rate = p.rate.map(|rate| std::iter::once(rate).chain(way).collect());
        [rate, p.time.filter(|_| !twice).map(|t| vec![t]), speed].into_iter().flatten().collect()
    }

    /// The bar over the land shows the time: nobody has hidden it, or nobody can.
    pub(super) fn bar_has_time(&self) -> bool {
        !self.script.clock_off || !crate::options::clock_may_go()
    }

    /// What slows the match down, where that is told.
    fn pulse_brake(&self) -> Option<Brake> {
        self.pulse.pace.as_ref()?.brake.filter(|_| !self.pulse_hidden)
    }

    /// How much of the corner they take.
    pub(super) fn pulse_height(&self) -> f32 {
        match (self.pulse_shown().is_empty(), self.pulse_brake()) {
            (true, _) => 0.0,
            (_, None) => HIGH,
            (_, Some(_)) => HIGH + LOW + BELOW,
        }
    }

    /// The line below them is there.
    pub(crate) fn tells_brake(&self) -> bool {
        self.pulse_height() > HIGH
    }

    /// They tell the time, so that no other clock has to.
    pub(super) fn pulse_tells_time(&self) -> bool {
        self.pulse.time.is_some() && (!self.pulse_hidden || !crate::options::clock_may_go())
    }

    /// They are at this place.
    pub(super) fn on_pulse(&self, x: f32, y: f32) -> bool {
        self.pulse_at.is_some_and(|[l, t, w, h]| x >= l && y >= t && x < l + w && y < t + h)
    }

    /// As wide as a speed ever is: "0,7×" and "13×" have the same place.
    fn speed_place(&mut self, text: &str, (px, bold): Letters) -> f32 {
        [&times(0.5), &times(10.0), text].map(|t| self.text.wide(&widest(t), px, bold)).into_iter().fold(0.0, f32::max)
    }

    pub(super) fn draw_pulse(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch) {
        self.pulse_at = None;
        let shown = self.pulse_shown();
        // each part of each, and how wide its place is
        let mut parts: Vec<Vec<(String, f32)>> = Vec::new();
        for all in shown {
            let of_speed = all.len() == 2 && all[1].ends_with('×');
            let mut wide = |(n, text): (usize, String)| {
                let w = if of_speed && n == 1 { self.speed_place(&text, LETTERS) } else { self.text.wide(&place_of(&text), LETTERS.0, LETTERS.1) };
                (text, w.ceil())
            };
            parts.push(all.into_iter().enumerate().map(&mut wide).collect());
        }
        let mut wide: Vec<f32> = parts.iter().map(|p| p.iter().map(|p| p.1).sum::<f32>() + NEAR * (p.len() - 1) as f32).collect();
        let (right, y) = (self.corner_right(), self.glance.height());
        let left = super::edges::WIDTH.max(self.map_shape().w as f32);
        // (on a narrow phone the time goes before the pictures a second)
        let time_next = parts.get(1).zip(self.pulse.time.as_ref()).is_some_and(|(next, time)| next[0].0 == *time);
        if time_next && first_goes(&wide, left, right) {
            parts.remove(0);
            wide.remove(0);
        }
        let ends = places(&wide, left, right);
        let Some((end, w)) = ends.last().zip(wide.get(ends.len().saturating_sub(1))) else { return };
        let mut from = end - w - SIDE;
        // (where there is no room for the line below, its letters are smaller)
        let slow = self.pulse.pace.as_ref().and_then(|p| p.slow.clone());
        let low = self.pulse_brake().map(|b| {
            let (colour, whose, speed, why) = below(b);
            let mut wide = |px: f32, why: &str| [self.text.wide(&whose, px, true), self.speed_place(&speed, (px, true)), self.text.wide(why, px, false)];
            let room = right - left - 2.0 * SIDE - NEAR - APART;
            let mut fits = |why: &str, least: u32| (least..=SMALL as u32).rev().map(|px| px as f32).find(|px| wide(*px, why).iter().sum::<f32>() <= room);
            // (who it is may be long: where that cannot be read there are fewer words, and the box has the names)
            let (px, why) = match slow.and_then(|slow| Some((fits(&slow, LEAST)?, slow))) {
                Some(named) => named,
                None => (fits(&why, 8).unwrap_or(8.0), why),
            };
            let [a, b, c] = wide(px, &why);
            (colour, px, [(whose, a), (speed, b), (why, c)])
        });
        if let Some((_, _, [a, b, c])) = &low {
            from = from.min(right - 2.0 * SIDE - (a.1 + b.1 + c.1 + NEAR + APART).ceil());
        }
        let all = [from, y, right - from, self.pulse_height()];
        self.pulse_at = Some(all);
        let gpu = (device, queue);
        // (it hangs in the corner, or below a bar at the upper edge)
        let sides = Sides { left: true, top: y > 0.0, right: right < self.screen.0 as f32, bottom: true };
        self.draw_sign(gpu, cache, batch, all, sides);
        let time = self.pulse.time.clone();
        for (of, end) in parts.iter().zip(ends) {
            let mut end = end;
            for (text, w) in of.iter().rev() {
                let colour = if time.as_ref() == Some(text) { coat().ink } else { coat().quiet };
                let long = self.text.wide(text, LETTERS.0, LETTERS.1);
                self.say(gpu, cache, batch, text, LETTERS, colour, [end - long, y, HIGH]);
                end -= w + NEAR;
            }
        }
        if let Some((colour, px, [whose, speed, why])) = low {
            let (x, y) = (from + SIDE, y + HIGH);
            let ends = x + whose.1 + NEAR + speed.1 - self.text.wide(&speed.0, px, true);
            self.say(gpu, cache, batch, &whose.0, (px, true), colour, [x, y, LOW]);
            self.say(gpu, cache, batch, &speed.0, (px, true), colour, [ends, y, LOW]);
            self.say(gpu, cache, batch, &why.0, (px, false), coat().ink, [right - SIDE - why.1, y, LOW]);
        }
    }

    /// More about the speed, for whoever points at the numbers or has tapped on them.
    pub(super) fn draw_pulse_told(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, cache: &mut SpriteCache, batch: &mut Batch) {
        let pointed = !self.touch && self.on_pulse(self.pointer.0, self.pointer.1) && self.label.spot().is_some();
        let Some([_, top, _, high]) = self.pulse_at.filter(|_| pointed || self.touch && self.pulse_open) else { return };
        let Some(pace) = self.pulse.pace.clone() else { return };
        let right = self.corner_right();
        let w = BOX.min(right - 2.0 * SIDE);
        let inner = w - 2.0 * flat::PAD[0];
        let mut rows = vec![(tr!("pulse-set"), times(pace.wanted), coat().ink)];
        if let Some(b) = pace.brake {
            let (colour, whose, speed, _) = below(b);
            rows.push((whose, speed, colour));
        }
        let last = pace.slow.or(pace.brake.map(advice)).map_or(Vec::new(), |t| flat::lines(&mut self.text, &t, inner, flat::TEXT));
        let between = if last.is_empty() { 0.0 } else { 6.0 };
        let h = 2.0 * flat::PAD[1] + flat::LINE * (1 + rows.len() + last.len()) as f32 + between;
        let spot = self.label.spot().filter(|_| super::explain::at_pointer(self.touch));
        let (x, y) = match spot {
            // (what it is about stays to be seen)
            Some(spot) => {
                let [x, y] = super::explain::under(spot, [w, h], [right - SIDE, self.screen.1 as f32]);
                (x, y.max(top + high + 8.0))
            }
            None => ((right - SIDE - w).round(), top + high + 8.0),
        };
        let gpu = (device, queue);
        self.draw_label(gpu, cache, batch, [x, y, w, h]);
        let (x, mut y) = (x + flat::PAD[0], y + flat::PAD[1]);
        self.say(gpu, cache, batch, &tr!("pulse-title"), flat::TITLE, coat().name, [x, y, flat::LINE]);
        for (name, speed, colour) in &rows {
            y += flat::LINE;
            let long = self.text.wide(speed, flat::TEXT.0, flat::TEXT.1);
            self.say(gpu, cache, batch, name, flat::TEXT, *colour, [x, y, flat::LINE]);
            self.say(gpu, cache, batch, speed, flat::TEXT, *colour, [x + inner - long, y, flat::LINE]);
        }
        y += flat::LINE + between;
        for line in &last {
            self.say(gpu, cache, batch, line, flat::TEXT, coat().quiet, [x, y, flat::LINE]);
            y += flat::LINE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pulse::{Paced, Pulse};

    /// Whatever the numbers are and whatever comes beside them, nothing moves; and nothing lies on the panel.
    #[test]
    fn nothing_moves() {
        for (few, many) in [("1 FPS", "144 FPS"), ("– FPS", "999 FPS"), ("(4 ms)", "(250 ms)"), ("(– ms)", "(999 ms)"), ("0:00:01", "9:48:57"), ("9:59:59", "10:00:00")] {
            assert_eq!(place_of(few), place_of(many));
        }
        assert_eq!(widest("Peace: 59:31"), "Peace: 00:00");
        let first = |wide: &[f32]| places(wide, 210.0, 800.0)[0];
        assert_eq!(first(&[50.0]), 788.0);
        assert_eq!(places(&[50.0, 44.0, 30.0], 210.0, 800.0), [788.0, 720.0, 658.0]);
        // (a phone held upright)
        assert_eq!(places(&[50.0, 44.0, 30.0], 210.0, 360.0), [348.0, 280.0]);
        assert_eq!(places(&[50.0], 210.0, 230.0).len(), 1);
        assert_eq!([360.0, 300.0].map(|right| first_goes(&[50.0, 44.0, 30.0], 210.0, right)), [false, true]);
        assert!(!first_goes(&[50.0], 210.0, 230.0));
    }

    /// Once is enough: where the bar at the upper edge has the time, the other numbers stay, and no
    /// other clock comes in its place (with the installed game only).
    #[test]
    fn the_time_is_told_once() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        let some = |s: &str| Some(s.to_owned());
        ui.pulse = Pulse { time: some("0:00:23"), rate: some("60 FPS"), delay: some("40 ms"), speed: None, pace: Some(Paced { wanted: 1.0, brake: None, slow: None, net: Some(Some(40)) }) };
        assert_eq!(ui.pulse_shown(), [vec!["60 FPS", "(40 ms)"], vec!["0:00:23"]]);
        // no key hides it, only what is beside it
        ui.pulse_hidden = true;
        assert_eq!(ui.pulse_shown(), [["0:00:23"]]);
        assert!(ui.pulse_tells_time());
        ui.script.clock_off = true;
        assert!(ui.bar_has_time());
        (ui.pulse_hidden, ui.script.clock_off) = (false, false);
        ui.bar_tells_time = true;
        assert_eq!(ui.pulse_shown(), [["60 FPS", "(40 ms)"]]);
        assert!(ui.pulse_tells_time());
        // the speed is there unless it is the usual one, and a line below only while something slows the match down
        for (wanted, reached, shown, high) in [(1.0, None, 1, HIGH), (30.0, None, 2, HIGH), (30.0, Some(13.0), 2, HIGH + LOW + BELOW), (1.0, Some(0.7), 1, HIGH + LOW + BELOW)] {
            ui.pulse.pace = Some(Paced { wanted, brake: reached.map(|reached| Brake { reached, by: By::Machine }), slow: None, net: None });
            assert_eq!((ui.pulse_shown().len(), ui.pulse_height()), (shown, high), "{wanted} {reached:?}");
            assert_eq!(ui.tells_brake(), reached.is_some());
        }
        let place = |ui: &mut Ui, s: f32| ui.speed_place(&times(s), LETTERS);
        assert_eq!(place(&mut ui, 0.5), place(&mut ui, 60.0));
        ui.pulse = Pulse { time: some("0:00:23"), ..Default::default() };
        assert_eq!(ui.pulse_height(), 0.0);
    }

    /// "You have won" can be read and pressed below the bar (with the installed game only).
    #[test]
    fn the_end_is_told_below_the_bar() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.screen = (1200, 540);
        ui.script.banner = Some("Won".into());
        let first = |ui: &Ui| (0..540).find(|y| ui.overlay_hit(705.0, *y as f32));
        assert_eq!(first(&ui), Some(10));
        ui.bar_below = 40.0;
        assert_eq!(first(&ui), Some(44));
    }
}
