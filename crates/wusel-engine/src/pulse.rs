//! The numbers at the small map of a match (option `clock`): how long it has lasted, how many
//! pictures a second there are, in a network match how long the way there and back takes, and a
//! speed other than the usual one.

/// How the option counts.
const ALL: i32 = 2;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pulse {
    pub time: Option<String>,
    pub rate: Option<String>,
    pub delay: Option<String>,
    pub speed: Option<String>,
}

impl Pulse {
    pub fn now(seconds: i64, delay: Option<u32>, speed: f32) -> Pulse {
        Pulse::of(crate::options::value("clock"), seconds, crate::fps::rate(), delay, speed)
    }

    fn of(option: i32, seconds: i64, rate: u32, delay: Option<u32>, speed: f32) -> Pulse {
        Pulse {
            time: (option > 0).then(|| crate::ui::script::hms(seconds)),
            rate: (option == ALL && rate > 0).then(|| format!("{rate} FPS")),
            delay: delay.filter(|_| option == ALL).map(|ms| format!("{ms} ms")),
            speed: (option > 0 && (speed - 1.0).abs() > 0.01).then(|| match speed >= crate::pace::MOST {
                true => "×\u{221e}".into(),
                false => format!("×{}", (speed * 100.0).round() / 100.0),
            }),
        }
    }

    /// One number in each line, the widest first.
    pub fn lines(self) -> Vec<String> {
        [self.time, self.rate, self.delay, self.speed].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written() {
        let lines = |option, seconds, rate, delay, speed| Pulse::of(option, seconds, rate, delay, speed).lines();
        assert!(lines(0, 60, 60, Some(40), 2.0).is_empty());
        assert_eq!(lines(1, 3723, 60, Some(40), 1.0), ["1:02:03"]);
        assert_eq!(lines(1, 5, 60, None, 0.5), ["0:00:05", "×0.5"]);
        assert_eq!(lines(2, 5, 60, Some(40), 2.0), ["0:00:05", "60 FPS", "40 ms", "×2"]);
        assert_eq!(lines(1, 5, 60, None, crate::pace::MOST), ["0:00:05", "×\u{221e}"]);
        // (nothing has been counted yet)
        assert_eq!(lines(2, 5, 0, None, 1.0), ["0:00:05"]);
    }
}
