//! The numbers of a match (option `clock`), in Settlers IV in the upper right corner and in the other
//! games at the small map: how long it has lasted, how many pictures a second there are, in a network match
//! how long the way there and back takes, and a speed other than the usual one. Settlers IV has room for one
//! line more while something keeps the match from being as fast as it should be ([`Brake`]).

use std::time::{Duration, Instant};

/// How the option counts.
const ALL: i32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pulse {
    pub time: Option<String>,
    pub rate: Option<String>,
    pub delay: Option<String>,
    pub speed: Option<String>,
    /// Only in Settlers IV, which does not use [`Pulse::speed`]: how fast the match should be, and what slows it down.
    pub pace: Option<Paced>,
}

/// How fast a match of Settlers IV should be, and is.
#[derive(Clone, Debug, PartialEq)]
pub struct Paced {
    pub wanted: f32,
    pub brake: Option<Brake>,
    /// Whoever is too slow for a network match, in words: it is them.
    pub slow: Option<String>,
    /// In a network match: how long the way there and back takes, if that is known.
    pub net: Option<Option<u32>>,
}

impl Eq for Paced {}

/// A match is slower than it should be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brake {
    /// Times the normal speed.
    pub reached: f32,
    pub by: By,
}

/// Who slows it down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// This machine, and nobody else has to wait for it.
    Machine,
    /// This machine, for everybody.
    Us,
    /// The machine of somebody else.
    Others,
}

/// What is told of somebody who is too slow for a network match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slow {
    /// It is whoever sits here.
    pub own: bool,
    pub text: String,
}

/// How a machine gets on in a network match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Net {
    Runs,
    /// It has to wait for another one,
    Waits,
    /// or others for this one.
    Lags,
}

/// Finds out what slows a match down, without haste: a short hiccup is not told, and what is told
/// stays for a while.
#[derive(Clone, Copy, Debug, Default)]
pub struct Watch {
    shown: Option<Brake>,
    /// Since when it is another way than what is shown.
    other: Option<Instant>,
    /// When this machine last waited for another one, and when it was last behind itself.
    waited: Option<Instant>,
    lagged: Option<Instant>,
}

impl Watch {
    /// So long something slows the match down before that is told: a little more than the two spans of
    /// [`wusel_input::speed::Pace`] that one short standstill can fall into.
    const COMES: Duration = Duration::from_millis(3200);
    /// So long it is over before that goes.
    const GOES: Duration = Duration::from_secs(2);
    /// So long both of these count: more than [`wusel_input::speed::Pace`] needs to measure.
    const COUNTS: Duration = Duration::from_secs(3);

    /// `reached`: how fast the match is, if that is too slow. `net`: with others over a network.
    pub fn look(&mut self, now: Instant, reached: Option<f32>, net: Option<Net>) -> Option<Brake> {
        match net {
            Some(Net::Waits) => self.waited = Some(now),
            Some(Net::Lags) => self.lagged = Some(now),
            Some(Net::Runs) | None => {}
        }
        let lately = |at: Option<Instant>| at.is_some_and(|at| now.saturating_duration_since(at) < Self::COUNTS);
        // (whoever has caught up with the others waits for them for a moment, too)
        let by = match net {
            None => By::Machine,
            Some(_) if lately(self.waited) && !lately(self.lagged) => By::Others,
            Some(_) => By::Us,
        };
        let is = reached.map(|reached| Brake { reached, by });
        let calm = if is.is_some() { Self::COMES } else { Self::GOES };
        if is.is_some() == self.shown.is_some() {
            (self.shown, self.other) = (is, None);
        } else if now.saturating_duration_since(*self.other.get_or_insert(now)) >= calm {
            (self.shown, self.other) = (is, None);
        }
        self.shown
    }
}

/// "13×", "0,7×": from ten on nobody needs a tenth.
pub fn times(speed: f32) -> String {
    let speed = if speed >= 10.0 { speed.round() } else { speed };
    wusel_menu::words::decimal(crate::home::gather::language(), &crate::pace::said(speed, None))
}

impl Pulse {
    /// `speed`: the wanted one, and what the machine reaches if that is less.
    pub fn now(seconds: i64, delay: Option<u32>, speed: (f32, Option<f32>)) -> Pulse {
        Pulse::of(crate::options::value("clock"), seconds, crate::fps::rate(), delay, speed)
    }

    fn of(option: i32, seconds: i64, rate: u32, delay: Option<u32>, (speed, reached): (f32, Option<f32>)) -> Pulse {
        Pulse {
            time: (option > 0).then(|| crate::ui::script::hms(seconds)),
            // (nothing has been counted yet: its place is there)
            rate: (option == ALL).then(|| if rate > 0 { format!("{rate} FPS") } else { "– FPS".into() }),
            delay: delay.filter(|_| option == ALL).map(|ms| format!("{ms} ms")),
            speed: (option > 0 && (speed - 1.0).abs() > 0.01).then(|| crate::pace::said(speed, reached)),
            pace: None,
        }
    }

    /// What no key hides ([`crate::options::clock_may_go`]), as [`lines`](Self::lines) has it.
    pub fn stays(&self) -> Vec<String> {
        self.time.iter().filter(|_| !crate::options::clock_may_go()).cloned().collect()
    }

    /// One number in each line, the widest first.
    pub fn lines(self) -> Vec<String> {
        [self.time, self.rate, self.delay, self.speed].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It comes after three seconds, stays while the number changes, and goes two seconds after it is over.
    #[test]
    fn what_slows_it_down_is_told_calmly() {
        let start = Instant::now();
        let at = |s: f32| start + Duration::from_secs_f32(s);
        let brake = |reached, by| Some(Brake { reached, by });
        let mut w = Watch::default();
        assert_eq!(w.look(at(0.0), Some(13.0), None), None);
        assert_eq!(w.look(at(3.1), Some(13.0), None), None);
        assert_eq!(w.look(at(3.3), Some(13.0), None), brake(13.0, By::Machine));
        assert_eq!(w.look(at(3.4), Some(14.0), None), brake(14.0, By::Machine));
        assert_eq!(w.look(at(3.6), None, None), brake(14.0, By::Machine));
        // (a moment without it is no end)
        assert_eq!(w.look(at(4.0), Some(12.0), None), brake(12.0, By::Machine));
        assert_eq!(w.look(at(5.0), None, None), brake(12.0, By::Machine));
        assert_eq!(w.look(at(7.1), None, None), None);
        // a hiccup is not told
        assert_eq!(w.look(at(8.0), Some(5.0), None), None);
        assert_eq!(w.look(at(8.5), None, None), None);
        assert_eq!(w.look(at(10.4), Some(5.0), None), None);
    }

    /// Nobody is told of a standstill of a second, whenever it falls into what [`wusel_input::speed::Pace`] measures.
    #[test]
    fn a_hiccup_is_not_told() {
        let start = Instant::now();
        let told = |from: u32, long: u32| {
            let (mut pace, mut w, mut tick, mut left) = (wusel_input::speed::Pace::default(), Watch::default(), 0, 0);
            (0..1200).any(|n| {
                let (now, stands) = (start + Duration::from_millis(u64::from(n) * 16), (from..from + long).contains(&(n * 16)));
                left += if stands { 0 } else { 16 };
                (tick, left) = (tick + left / 71, left % 71);
                pace.look(now, tick, 71.0, 1.0);
                w.look(now, pace.behind(), Some(Net::Waits)).is_some()
            })
        };
        assert!((0..100).all(|n| !told(5000 + n * 16, 1000)));
        assert!(told(5000, 6000), "a long one is");
    }

    #[test]
    fn who_slows_it_down() {
        let start = Instant::now();
        let at = |s: f32| start + Duration::from_secs_f32(s);
        let by = |net: &dyn Fn(u32) -> Net| {
            let mut w = Watch::default();
            (0..100).filter_map(|n| w.look(at(n as f32 * 0.1), Some(0.7), Some(net(n)))).last().map(|b| b.by)
        };
        assert_eq!(by(&|_| Net::Runs), Some(By::Us));
        // (a host does not wait all the time: a guest tells only now and then how far it is)
        assert_eq!(by(&|n| if n % 20 == 0 { Net::Waits } else { Net::Runs }), Some(By::Others));
        assert_eq!(by(&|n| if n < 10 { Net::Waits } else { Net::Runs }), Some(By::Us), "long ago");
        // (a guest that stood still for a moment waits as soon as it has caught up)
        assert_eq!(by(&|n| if n % 20 == 0 { Net::Lags } else { Net::Waits }), Some(By::Us));
    }

    #[test]
    fn what_is_written() {
        let lines = |option, seconds, rate, delay, speed| Pulse::of(option, seconds, rate, delay, (speed, None)).lines();
        assert!(lines(0, 60, 60, Some(40), 2.0).is_empty());
        assert_eq!(lines(1, 3723, 60, Some(40), 1.0), ["1:02:03"]);
        assert_eq!(lines(1, 5, 60, None, 0.5), ["0:00:05", "0.5×"]);
        assert_eq!(lines(2, 5, 60, Some(40), 2.0), ["0:00:05", "60 FPS", "40 ms", "2×"]);
        assert_eq!(lines(1, 5, 60, None, crate::pace::MOST), ["0:00:05", "∞×"]);
        assert_eq!(lines(2, 5, 0, None, 1.0), ["0:00:05", "– FPS"]);
    }
}
