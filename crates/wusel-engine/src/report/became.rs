// SPDX-License-Identifier: GPL-3.0-or-later

//! What became of the reports that were sent. No server is asked and nobody needs an account: `reports.json` of this crate
//! says it, which is part of the program, so a new version brings the news with it. It has the number of a report and the
//! version it is done in, or nothing while somebody works on it: `{ "4711": "", "4630": "0.5.5476" }`.

use std::collections::BTreeMap;
use wusel_menu::world::ReportState;

const KNOWN: &str = include_str!("../../reports.json");

fn in_list(list: &str, number: &str, running: &str) -> ReportState {
    let all: BTreeMap<String, String> = serde_json::from_str(list).unwrap_or_default();
    match all.get(number).map(String::as_str) {
        None => ReportState::Arrived,
        // (a program made between two versions does not have it in every case)
        Some(v) if v.is_empty() || crate::updater::newer(v, running) => ReportState::InWork,
        Some(v) => ReportState::Released(v.into()),
    }
}

/// Of a report that has arrived under this number.
pub fn of(number: &str) -> ReportState {
    in_list(KNOWN, number, crate::updater::VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_says_what_became_of_it() {
        let list = r#"{ "1": "", "2": "0.5.100", "3": "0.6.1" }"#;
        let of = |n| in_list(list, n, "0.5.200");
        assert_eq!([of("1"), of("2"), of("3"), of("4")], [ReportState::InWork, ReportState::Released("0.5.100".into()), ReportState::InWork, ReportState::Arrived]);
        assert!(serde_json::from_str::<BTreeMap<String, String>>(KNOWN).is_ok());
    }
}
