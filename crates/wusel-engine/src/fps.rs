//! Frame-time log for performance checks on devices (the goal on phones and
//! tablets is a locked 60 fps). Every 10 s of play one log line: frames, mean
//! frame interval, the slowest interval, refreshes a 60 Hz display had without
//! a new frame, and the CPU time per frame (all of it until present, and the
//! simulation's share with its slowest frame).
//! The `frame_log` option: off, phones and tablets (logcat tag
//! `wusel-engine`), or on; `WUSEL_FPS=1`/`0` overrides it.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use wusel_gpu3d::Drawn;

const WINDOW: Duration = Duration::from_secs(10);

/// The phases of drawing a game frame ([`lap`]), logged with the summary.
pub const PHASES: [&str; 7] = ["prep", "dynamic", "terrain objs", "sort+batch", "minimap", "ui", "submit"];

thread_local! {
    static LAP: Cell<Option<Instant>> = const { Cell::new(None) };
    static PHASE_US: RefCell<[u64; PHASES.len()]> = const { RefCell::new([0; PHASES.len()]) };
}

/// Start timing the phases of a frame (only while the log is on).
pub fn begin() {
    LAP.with(|l| l.set(ON.with(|o| o.get()).then(Instant::now)));
}

/// The time since [`begin`] or the last lap went to `PHASES[phase]`.
pub fn lap(phase: usize) {
    LAP.with(|l| {
        if let Some(t) = l.get() {
            let now = Instant::now();
            PHASE_US.with(|p| p.borrow_mut()[phase] += (now - t).as_micros() as u64);
            l.set(Some(now));
        }
    });
}

/// The most pictures a second that the player wants (option `frame_limit`); 0: as many as the screen
/// shows.
pub fn limit() -> u32 {
    [0, 30, 60, 120].get(crate::options::value("frame_limit") as usize).copied().unwrap_or(0)
}

/// So long the next picture has to wait, `since` the last one was shown. (A little less than its
/// share of the second: then the screen's own beat says when, and none of its turns is missed.)
pub fn rest(since: Duration, limit: u32) -> Duration {
    match limit {
        0 => Duration::ZERO,
        n => (Duration::from_millis(980) / n).saturating_sub(since),
    }
}

/// Pictures and microseconds since the last count, and what that was.
#[derive(Clone, Copy)]
struct Count {
    frames: u32,
    us: u64,
    rate: u32,
}

impl Count {
    const NONE: Count = Count { frames: 0, us: 0, rate: 0 };

    /// One more picture after so long; counted anew each second.
    fn add(&mut self, us: u64) {
        // (a pause is no picture)
        if us >= 1_000_000 {
            return;
        }
        (self.frames, self.us) = (self.frames + 1, self.us + us);
        if self.us >= 1_000_000 {
            *self = Count { rate: (f64::from(self.frames) * 1e6 / self.us as f64).round() as u32, ..Count::NONE };
        }
    }
}

thread_local! {
    static COUNT: Cell<Count> = const { Cell::new(Count::NONE) };
}

/// How many pictures a second there are; 0 before the first second is over.
pub fn rate() -> u32 {
    COUNT.with(|c| c.get().rate)
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

pub struct FrameStats {
    on: bool,
    start: Instant,
    frames: u32,
    sum_us: u64,
    worst_us: u64,
    work_us: u64,
    sim_us: u64,
    sim_worst_us: u64,
    /// The land in 3D: how its last picture was drawn, and what it took.
    pub land: Option<Drawn>,
}

impl FrameStats {
    pub fn new() -> Self {
        // `WUSEL_FPS` wins over the option (off, phones and tablets, on)
        let on = match std::env::var_os("WUSEL_FPS") {
            Some(v) => v != "0",
            None => match crate::options::value("frame_log") {
                0 => false,
                1 => cfg!(target_os = "android"),
                _ => true,
            },
        };
        ON.with(|o| o.set(on));
        FrameStats {
            on,
            start: Instant::now(),
            frames: 0,
            sum_us: 0,
            worst_us: 0,
            work_us: 0,
            sim_us: 0,
            sim_worst_us: 0,
            land: None,
        }
    }

    /// Counts whatever the option says, until somebody asks for the [`summary`](Self::summary).
    pub fn always() -> Self {
        let stats = FrameStats { on: true, ..FrameStats::new() };
        ON.with(|o| o.set(true));
        PHASE_US.with(|p| p.borrow_mut().fill(0));
        stats
    }

    /// One drawn frame: `interval` since the previous one, `work` = the time
    /// this frame took on the CPU, `sim` = the part of it spent simulating.
    pub fn frame(&mut self, interval: Duration, work: Duration, sim: Duration) {
        let us = interval.as_micros() as u64;
        COUNT.with(|c| {
            let mut count = c.get();
            count.add(us);
            c.set(count);
        });
        crate::report::measured::frame(interval, work, sim);
        if !self.on {
            return;
        }
        // a pause (menu, app in the background) is no frame interval
        if us < 1_000_000 {
            self.frames += 1;
            self.sum_us += us;
            self.worst_us = self.worst_us.max(us);
            self.work_us += work.as_micros() as u64;
            let sim = sim.as_micros() as u64;
            self.sim_us += sim;
            self.sim_worst_us = self.sim_worst_us.max(sim);
        }
        if self.start.elapsed() >= WINDOW {
            if let Some(line) = self.summary() {
                log::info!("{line}");
            }
            *self = FrameStats { on: true, start: Instant::now(), ..FrameStats::new() };
        }
    }

    pub fn summary(&self) -> Option<String> {
        let n = self.frames as u64;
        if n == 0 {
            return None;
        }
        let mean = self.sum_us as f64 / n as f64 / 1000.0;
        // refreshes in the measured time that showed no new frame
        let dropped = (self.sum_us as f64 / 16_666.7).round() as i64 - n as i64;
        let ms = |us: u64| us as f64 / 1000.0;
        let phases = PHASE_US.with(|p| std::mem::take(&mut *p.borrow_mut()));
        let phases: Vec<String> = PHASES
            .iter()
            .zip(phases)
            .filter(|(_, us)| *us > 0)
            .map(|(name, us)| format!("{name} {:.1}", ms(us) / n as f64))
            .collect();
        let phases = if phases.is_empty() { String::new() } else { format!("; draw: {}", phases.join(", ")) };
        let land = self.land.map(|land| format!("; land in 3D: {land}"));
        Some(format!(
            "frames: {} in {:.1} s, {:.1} fps, mean {:.1} ms, worst {:.1} ms, dropped at 60 Hz {}, cpu {:.1} ms/frame (sim {:.1}, worst {:.1}){}{}",
            n,
            self.start.elapsed().as_secs_f64(),
            1000.0 / mean,
            mean,
            ms(self.worst_us),
            dropped.max(0),
            ms(self.work_us) / n as f64,
            ms(self.sim_us) / n as f64,
            ms(self.sim_worst_us),
            phases,
            land.unwrap_or_default(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_a_second() {
        let mut c = Count::NONE;
        (0..59).for_each(|_| c.add(16_667));
        assert_eq!(c.rate, 0);
        c.add(5_000_000);
        c.add(16_667);
        assert_eq!((c.rate, c.frames), (60, 0));
        (0..30).for_each(|_| c.add(33_334));
        assert_eq!(c.rate, 30);
    }

    #[test]
    fn a_picture_waits_for_its_turn() {
        let ms = Duration::from_millis;
        assert_eq!(rest(ms(1), 0), Duration::ZERO);
        // at 30 a second every second turn of a screen with 60, at 60 each of them
        assert!(rest(ms(16), 30) > ms(16) && rest(ms(33), 30) == Duration::ZERO);
        assert!(rest(ms(10), 60) > ms(6) && rest(Duration::from_micros(16_600), 60) == Duration::ZERO);
        for (option, most) in [(0, 0), (1, 30), (2, 60), (3, 120)] {
            crate::options::EVERY.set(Some(option));
            assert_eq!(limit(), most);
        }
        crate::options::EVERY.set(None);
    }

    #[test]
    fn summary_counts_dropped_frames() {
        let mut s = FrameStats { on: true, ..FrameStats::new() };
        for _ in 0..29 {
            // jitter around vsync is no drop
            s.frame(Duration::from_micros(20_000), Duration::from_millis(4), Duration::ZERO);
            s.frame(Duration::from_micros(13_333), Duration::from_millis(4), Duration::ZERO);
        }
        s.frame(Duration::from_micros(33_333), Duration::from_millis(30), Duration::from_millis(25));
        s.frame(Duration::from_secs(5), Duration::ZERO, Duration::ZERO); // a pause: not counted
        let line = s.summary().unwrap();
        assert!(line.starts_with("frames: 59 in"), "{line}");
        assert!(line.contains("worst 33.3 ms, dropped at 60 Hz 1,"), "{line}");
        assert!(line.contains("(sim 0.4, worst 25.0)"), "{line}");
    }
}
