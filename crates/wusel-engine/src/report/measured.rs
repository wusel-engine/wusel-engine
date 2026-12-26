// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast it went in the last minute, for a report. Always counted: it costs nothing.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One second of a match.
#[derive(Clone, Copy, Default)]
struct Second {
    frames: u32,
    worst: Duration,
    work: Duration,
    sim: Duration,
    sim_worst: Duration,
}

#[derive(Default)]
struct Minute {
    all: VecDeque<Second>,
    now: Second,
    since: Option<Instant>,
}

const SECONDS: usize = 60;

static MINUTE: Mutex<Minute> = Mutex::new(Minute { all: VecDeque::new(), now: Second { frames: 0, worst: Duration::ZERO, work: Duration::ZERO, sim: Duration::ZERO, sim_worst: Duration::ZERO }, since: None });

/// One picture of a match: as [`crate::fps::FrameStats::frame`].
pub fn frame(interval: Duration, work: Duration, sim: Duration) {
    let mut m = MINUTE.lock().unwrap_or_else(PoisonError::into_inner);
    m.frame(Instant::now(), interval, work, sim);
}

impl Minute {
    fn frame(&mut self, now: Instant, interval: Duration, work: Duration, sim: Duration) {
        // (a pause is no slow picture)
        if interval < Duration::from_secs(1) {
            let s = &mut self.now;
            s.frames += 1;
            (s.worst, s.sim_worst) = (s.worst.max(interval), s.sim_worst.max(sim));
            (s.work, s.sim) = (s.work + work, s.sim + sim);
        }
        if now - *self.since.get_or_insert(now) >= Duration::from_secs(1) {
            self.since = Some(now);
            self.all.push_back(std::mem::take(&mut self.now));
            while self.all.len() > SECONDS {
                self.all.pop_front();
            }
        }
    }

    fn text(&self) -> Option<String> {
        let frames: u32 = self.all.iter().map(|s| s.frames).sum();
        if frames == 0 {
            return None;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let per = |all: Duration| ms(all) / f64::from(frames);
        let most = |of: fn(&Second) -> Duration| ms(self.all.iter().map(of).max().unwrap_or_default());
        let rates: Vec<String> = self.all.iter().map(|s| s.frames.to_string()).collect();
        Some(format!(
            "pictures a second: {:.1}\nslowest picture: {:.1} ms\nwork for a picture: {:.1} ms\nof it the match: {:.1} ms, at most {:.1} ms\npictures in each second: {}\n",
            f64::from(frames) / self.all.len() as f64,
            most(|s| s.worst),
            per(self.all.iter().map(|s| s.work).sum()),
            per(self.all.iter().map(|s| s.sim).sum()),
            most(|s| s.sim_worst),
            rates.join(" "),
        ))
    }
}

/// None if no match was shown.
pub fn text() -> Option<String> {
    MINUTE.lock().unwrap_or_else(PoisonError::into_inner).text()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_minute_counts() {
        let (mut m, begin) = (Minute::default(), Instant::now());
        assert_eq!(m.text(), None);
        let ms = Duration::from_millis;
        // two slow minutes, then one with 50 pictures a second
        let mut at = 0;
        while at < 120_000 {
            at += 100;
            m.frame(begin + ms(at), ms(100), ms(90), ms(70));
        }
        while at < 185_000 {
            at += 20;
            m.frame(begin + ms(at), ms(20), ms(8), ms(3));
        }
        let text = m.text().unwrap();
        assert!(text.starts_with("pictures a second: 50."), "{text}");
        assert!(text.contains("slowest picture: 20.0 ms") && text.contains("of it the match: 3.0 ms, at most 3.0 ms"), "{text}");
        // the program was away for a while
        m.frame(begin + ms(at + 9000), ms(9000), ms(8), ms(3));
        assert!(m.text().unwrap().contains("slowest picture: 20.0 ms"));
    }
}
