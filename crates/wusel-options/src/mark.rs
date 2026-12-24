// SPDX-License-Identifier: GPL-3.0-or-later

//! What people did with their presets, and which of thousands are at hand.

use serde_json::{Map, Value};

/// Characters of a group's name, and groups of one preset.
const GROUP: usize = 32;
const GROUPS: usize = 20;
/// Most of each kind in a [`short_list`].
const STARRED: usize = 12;
const USED: usize = 5;

/// What people did with a preset, built in or their own. It is theirs alone and never shared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub star: bool,
    /// It may be in several.
    pub groups: Vec<String>,
    /// Seconds since 1970; 0: never, or before there were marks.
    pub used: u64,
    pub added: u64,
    /// Somebody else sent it.
    pub received: bool,
}

impl Mark {
    pub(crate) fn read(all: &Map<String, Value>) -> Mark {
        let on = |key: &str| all.get(key).and_then(Value::as_bool).unwrap_or(false);
        let time = |key: &str| all.get(key).and_then(Value::as_u64).unwrap_or(0);
        let mut mark = Mark { star: on("star"), received: on("received"), used: time("used"), added: time("added"), groups: Vec::new() };
        for g in all.get("groups").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            mark.join(g);
        }
        mark
    }

    pub(crate) fn write(&self, all: &mut Map<String, Value>) {
        let mut put = |key: &str, there: bool, v: Value| {
            if there {
                all.insert(key.into(), v);
            } else {
                all.remove(key);
            }
        };
        put("star", self.star, true.into());
        put("groups", !self.groups.is_empty(), self.groups.clone().into());
        put("used", self.used > 0, self.used.into());
        put("added", self.added > 0, self.added.into());
        put("received", self.received, true.into());
    }

    /// Put it into a group as well.
    pub fn join(&mut self, group: &str) {
        let group = clean_group(group);
        if !group.is_empty() && self.groups.len() < GROUPS && !self.groups.contains(&group) {
            self.groups.push(group);
        }
    }

    pub fn part(&mut self, group: &str) {
        self.groups.retain(|g| g != group);
    }
}

/// The name of a group as typed.
pub fn clean_group(name: &str) -> String {
    let words: Vec<&str> = name.split(|c: char| c.is_control() || c.is_whitespace()).filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(GROUP).collect::<String>().trim().into()
}

/// A name to sort by: "Friday 9" comes before "Friday 10".
pub fn in_order(name: &str) -> String {
    let mut key = String::with_capacity(name.len() + 8);
    let mut rest = name;
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        let (before, from) = rest.split_at(at);
        let (number, after) = from.split_at(from.find(|c: char| !c.is_ascii_digit()).unwrap_or(from.len()));
        let number = number.trim_start_matches('0');
        // (the longer number is the larger one)
        key.push_str(&format!("{before}{:02}{number}", number.len()));
        rest = after;
    }
    key + rest
}

/// What the arrows go through where a preset is chosen, by their places in `all` (the name, whether
/// it is built in, and its mark): the built-in ones, those with a star and those used last. The one
/// in use is always there. Going through them moves none of them.
pub fn short_list(all: &[(&str, bool, &Mark)], active: usize) -> Vec<usize> {
    let mut places: Vec<usize> = (0..all.len()).collect();
    let mut newest = |most: usize, fits: &dyn Fn(&Mark) -> bool| {
        let mut some: Vec<usize> = places.extract_if(.., |n| !all[*n].1 && (fits(all[*n].2))).collect();
        some.sort_by_key(|n| (*n != active, std::cmp::Reverse(all[*n].2.used), *n));
        some.truncate(most);
        some.sort_by_cached_key(|n| (in_order(&all[*n].0.to_lowercase()), *n));
        some
    };
    let starred = newest(STARRED, &|m| m.star);
    let used = newest(USED, &|m| m.used > 0);
    let mut short: Vec<usize> = (0..all.len()).filter(|n| all[*n].1).chain(starred).chain(used).collect();
    if active < all.len() && !short.contains(&active) {
        short.push(active);
    }
    short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_names() {
        let mut all = ["b", "a 10", "a 9", "a", "a 010 b", "10", "2", "a 100000000000000000000", "a 9 b"];
        all.sort_by_key(|n| in_order(n));
        assert_eq!(all, ["2", "10", "a", "a 9", "a 9 b", "a 10", "a 010 b", "a 100000000000000000000", "b"]);
    }

    #[test]
    fn a_few_of_thousands() {
        let mut marks = vec![Mark::default(); 2000];
        let names: Vec<String> = (0..2000).map(|n| format!("Number {:04}", 3000 - n)).collect();
        let short = |marks: &[Mark], active| {
            let all: Vec<_> = marks.iter().enumerate().map(|(n, m)| (&*names[n], n < 3, m)).collect();
            short_list(&all, active)
        };
        assert_eq!(short(&marks, 1), [0, 1, 2]);
        assert_eq!(short(&marks, 77), [0, 1, 2, 77], "in use, and nobody knows since when");
        for n in 10..40 {
            marks[n].star = true;
        }
        for n in 100..200 {
            marks[n].used = n as u64;
        }
        let all = short(&marks, 1500);
        assert_eq!(all.len(), 3 + STARRED + USED + 1);
        assert_eq!(all[3 + STARRED..], [199, 198, 197, 196, 195, 1500], "by name");
        // whoever goes through them with the arrows finds them where they were
        marks[1500].used = 1000;
        for (later, pair) in short(&marks, 1500).windows(2).enumerate() {
            marks[pair[0]].used = 1001 + later as u64;
            let new = short(&marks, pair[0]);
            let at = new.iter().position(|n| *n == pair[0]).unwrap();
            assert_eq!((new.len(), new[at + 1]), (3 + STARRED + USED, pair[1]));
        }
        // one with a star is there while it counts, however many there are
        assert!(short(&marks, 39).contains(&39));
    }
}
