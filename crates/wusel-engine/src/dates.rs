// SPDX-License-Identifier: GPL-3.0-or-later
//! Dates and times as the reader's language writes them (`date-day` in `i18n/*.ftl`), the same
//! in every menu: savegames, replays, releases.

use jiff::{Timestamp, civil, tz::TimeZone};

/// A day: 24.12.2026.
pub fn day(d: civil::Date) -> String {
    let month = usize::try_from(d.month()).unwrap_or(1);
    tr!(
        "date-day",
        year = d.year().to_string().as_str(),
        month = format!("{month:02}").as_str(),
        name = tr!("save-months").split_whitespace().nth(month - 1).unwrap_or_default(),
        day = format!("{:02}", d.day()).as_str(),
        bare = d.day().to_string().as_str()
    )
}

/// The same of a day as releases have it (`2026-12-24`); what is none stays as it is.
pub fn day_of(iso: &str) -> String {
    iso.parse().map_or_else(|_| iso.into(), day)
}

/// The month of a Unix time as it stands after "since": December 2026. The same month wherever the
/// player lives. Empty: the time is not known (0).
pub fn month(t: i64) -> String {
    let Some(at) = Timestamp::from_second(t).ok().filter(|_| t > 0) else { return String::new() };
    let d = at.to_zoned_datetime(TimeZone::UTC);
    let month = usize::try_from(d.month()).unwrap_or(1);
    let months = tr!("since-months");
    tr!("since-month", month = months.split_whitespace().nth(month - 1).unwrap_or_default(), year = d.year().to_string().as_str())
}

/// The day of a Unix time, where the player lives (as text `2026-12-24`, for names of files).
pub fn day_at(t: i64) -> civil::Date {
    Timestamp::from_second(t).unwrap_or_default().to_zoned_datetime(TimeZone::system()).date()
}

/// Day and time of a Unix time, where the player lives: 24.12.2026 20:15.
pub fn moment(t: i64) -> String {
    moment_in(t, TimeZone::system())
}

fn moment_in(t: i64, zone: TimeZone) -> String {
    let at = Timestamp::from_second(t).unwrap_or_default().to_zoned_datetime(zone);
    format!("{} {:02}:{:02}", day(at.date()), at.hour(), at.minute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_people_write_them() {
        assert_eq!(moment_in(1763550000, TimeZone::UTC), "19 Nov 2025 11:00");
        assert_eq!(moment_in(1763550000, TimeZone::fixed(jiff::tz::offset(14))), "20 Nov 2025 01:00");
        assert_eq!((day_of("2026-12-24").as_str(), day_of("2027-01-05").as_str()), ("24 Dec 2026", "5 Jan 2027"));
        assert_eq!((day_of("").as_str(), day_of("soon").as_str()), ("", "soon"));
        assert_eq!((month(1763550000).as_str(), month(1798761599).as_str(), month(0).as_str(), month(i64::MAX).as_str()), ("November 2025", "December 2026", "", ""));
        for (language, text) in crate::tr::CATALOGS {
            let line = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).expect(language);
            assert_eq!(line("since-months = ").split_whitespace().count(), 12, "{language}");
            assert!(line("since-month = ").contains("$month") && line("since-month = ").contains("$year"), "{language}");
        }
        // (every language says all three, in its own order)
        for (language, text) in crate::tr::CATALOGS {
            let line = text.lines().find_map(|l| l.strip_prefix("date-day = ")).expect(language);
            assert!((line.contains("$day") || line.contains("$bare")) && line.contains("$year") && (line.contains("$month") || line.contains("$name")), "{language}: {line}");
        }
    }
}
