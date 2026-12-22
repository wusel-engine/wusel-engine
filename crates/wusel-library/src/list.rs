// SPDX-License-Identifier: GPL-3.0-or-later

//! Searching and sorting the list.

use crate::entry::{Entry, Kind};
use std::cmp::Ordering;
use std::ops::RangeInclusive;
use wusel_catalog::{Land, Language, SizeClass, fold};

/// Empty or `None` = everything.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    /// Words that all have to be in the title, an author, the collector or
    /// the id.
    pub text: String,
    /// `s2`, `wl` …
    pub games: Vec<String>,
    pub kinds: Vec<Kind>,
    /// Entries whose number of players is not known do not fit.
    pub players: Option<RangeInclusive<u8>>,
    pub sizes: Vec<SizeClass>,
    pub lands: Vec<Land>,
    pub single_player: Option<bool>,
    pub coop: Option<bool>,
    pub scripted: Option<bool>,
    /// Entries with texts in this language, or without any that matter.
    pub texts_in: Option<Language>,
    /// Only what is on one of our lists.
    pub picks: bool,
    /// Keys of [`crate::Index::sources`].
    pub sources: Vec<String>,
    /// Only entries with this tag, `random` or `tournament`.
    pub tag: Option<String>,
    /// Without an address there is only the page.
    pub has_download: Option<bool>,
    pub installed: Option<bool>,
    /// Only what can be played with these games, add-ons and data: `s2`,
    /// `s3`, `s3:amazons`, `wl:data`. Needed entries of the list count as
    /// there, as they are loaded together.
    pub ready_with: Option<Vec<String>>,
    /// Also entries with `hide`.
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Title,
    /// Newest first; without a date last.
    Date,
    Size,
    Players,
    /// Ours first, campaigns before maps.
    Picks,
}

impl Entry {
    /// Width and height so that all games can be compared, as
    /// `wusel_catalog::MapEntry::extent`.
    fn area(&self) -> u64 {
        let k = if matches!(self.game.as_str(), "s2" | "wl") { 4 } else { 1 };
        (self.width as u64 * k) * (self.height as u64 * k)
    }

    /// As in the list of installed maps; `None`: not known.
    pub fn size_class(&self) -> Option<SizeClass> {
        let class = [(384, SizeClass::Small), (576, SizeClass::Medium), (768, SizeClass::Large)];
        let area = self.area();
        let found = class.iter().find(|(n, _)| area <= n * n).map_or(SizeClass::Huge, |c| c.1);
        (area > 0).then_some(found)
    }

    /// Do these games and add-ons suffice?
    pub fn ready_with(&self, there: &[String]) -> bool {
        // data brings its game along
        let game = matches!(self.kind, Kind::Data) || self.game == "wl" || there.contains(&self.game);
        game && self.needs.iter().all(|n| n.contains('/') || there.contains(n))
    }
}

/// Numbers of the entries that fit, in order. `installed`: is it?
pub fn find(
    entries: &[Entry],
    filter: &Filter,
    by: SortBy,
    descending: bool,
    language: Language,
    installed: impl Fn(&Entry) -> bool,
) -> Vec<usize> {
    let words: Vec<String> = fold(&filter.text).split_whitespace().map(String::from).collect();
    let mut found: Vec<(usize, String)> = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        if fits(e, filter) && filter.installed.is_none_or(|w| w == installed(e)) && has_words(e, &words) {
            found.push((i, fold(e.title.show(language))));
        }
    }
    let pick = |e: &Entry| (e.picks.is_empty(), e.kind != Kind::Campaign);
    found.sort_by(|(a, title_a), (b, title_b)| {
        let (a, b) = (&entries[*a], &entries[*b]);
        let first = match by {
            SortBy::Title => Ordering::Equal,
            SortBy::Date => b.date.cmp(&a.date),
            SortBy::Size => a.area().cmp(&b.area()),
            SortBy::Players => a.players.cmp(&b.players),
            SortBy::Picks => pick(a).cmp(&pick(b)),
        };
        // the id makes the order the same every time
        let titles = natural(title_a, title_b).then_with(|| a.id.cmp(&b.id));
        match (by, descending) {
            (SortBy::Title, true) => titles.reverse(),
            (_, true) => first.reverse().then(titles),
            (_, false) => first.then(titles),
        }
    });
    found.into_iter().map(|(i, _)| i).collect()
}

fn fits(e: &Entry, f: &Filter) -> bool {
    let one_of = |list: &[String], value: &str| list.is_empty() || list.iter().any(|x| x == value);
    let language = |l: Language| e.languages.is_empty() || e.languages.iter().any(|x| x == l.tag());
    (f.hidden || !e.hide)
        && one_of(&f.games, &e.game)
        && one_of(&f.sources, &e.source)
        && (f.kinds.is_empty() || f.kinds.contains(&e.kind))
        && f.players.as_ref().is_none_or(|p| p.contains(&e.players))
        && (f.sizes.is_empty() || e.size_class().is_some_and(|s| f.sizes.contains(&s)))
        && (f.lands.is_empty() || e.land.is_some_and(|l| f.lands.contains(&l)))
        && f.single_player.is_none_or(|w| w == e.single_player)
        && f.coop.is_none_or(|w| w == e.coop)
        && f.scripted.is_none_or(|w| w == e.scripted)
        && f.texts_in.is_none_or(language)
        && (!f.picks || !e.picks.is_empty())
        && f.tag.as_ref().is_none_or(|t| e.tags.contains(t))
        && f.has_download.is_none_or(|w| w == e.get.is_some())
        && f.ready_with.as_ref().is_none_or(|there| e.ready_with(there))
}

fn has_words(e: &Entry, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let mut all = e.id.clone();
    let texts = e.title.0.values().chain(&e.authors).chain(&e.collected_by);
    texts.for_each(|t| {
        all.push('\n');
        all.push_str(&fold(t));
    });
    words.iter().all(|w| all.contains(w))
}

/// `Map 2` before `Map 10`.
fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a, b);
    loop {
        let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
        let (n, m) = (digits(a), digits(b));
        if n > 0 && m > 0 {
            let (x, y) = (a[..n].trim_start_matches('0'), b[..m].trim_start_matches('0'));
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
            if order != Ordering::Equal {
                return order;
            }
            (a, b) = (&a[n..], &b[m..]);
            continue;
        }
        let (x, y) = (a.chars().next(), b.chars().next());
        match (x, y) {
            (Some(p), Some(q)) if p == q => (a, b) = (&a[p.len_utf8()..], &b[q.len_utf8()..]),
            _ => return x.cmp(&y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Words;

    fn entry(id: &str, title: &str, width: u32) -> Entry {
        let game = id.split('/').next().unwrap().to_string();
        Entry { id: id.into(), game, title: Words::name(title), width, height: width, ..Entry::default() }
    }

    fn ids(list: &[Entry], filter: Filter, by: SortBy, descending: bool) -> Vec<&str> {
        let found = find(list, &filter, by, descending, Language::English, |e| e.id.ends_with("/a"));
        found.into_iter().map(|i| list[i].id.as_str()).collect()
    }

    #[test]
    fn filters_and_order() {
        let mut list = vec![
            entry("s4/x/a", "Insel 10", 640),
            entry("s4/x/b", "Insel 2", 1024),
            entry("s2/x/c", "Ägypten", 64),
            entry("s3/x/d", "Crude", 256),
            entry("wl/x/e", "Data", 0),
        ];
        list[1].authors = vec!["Perlus".into()];
        list[1].date = Some("2011-02-18".into());
        list[1].picks = vec!["best-s4".into()];
        list[2].players = 3;
        list[2].needs = vec!["s2:x".into(), "s2/x/other".into()];
        list[3].hide = true;
        list[4].kind = Kind::Data;
        let all = Filter::default;
        assert_eq!(ids(&list, all(), SortBy::Title, false), ["s2/x/c", "wl/x/e", "s4/x/b", "s4/x/a"]);
        assert_eq!(ids(&list, all(), SortBy::Title, true)[0], "s4/x/a");
        assert_eq!(ids(&list, all(), SortBy::Date, false)[0], "s4/x/b");
        assert_eq!(ids(&list, all(), SortBy::Picks, false)[0], "s4/x/b");
        assert_eq!(ids(&list, all(), SortBy::Size, true)[0], "s4/x/b");
        let text = |t: &str| Filter { text: t.into(), ..all() };
        assert_eq!(ids(&list, text("agy"), SortBy::Title, false), ["s2/x/c"]);
        assert_eq!(ids(&list, text("insel perl"), SortBy::Title, false), ["s4/x/b"]);
        assert_eq!(ids(&list, Filter { hidden: true, games: vec!["s3".into()], ..all() }, SortBy::Title, false), ["s3/x/d"]);
        assert_eq!(ids(&list, Filter { installed: Some(true), ..all() }, SortBy::Title, false), ["s4/x/a"]);
        assert_eq!(ids(&list, Filter { players: Some(2..=4), ..all() }, SortBy::Title, false), ["s2/x/c"]);
        assert_eq!(ids(&list, Filter { sizes: vec![SizeClass::Small], ..all() }, SortBy::Title, false), ["s2/x/c"]);
        let ready = |there: &[&str]| Filter { ready_with: Some(there.iter().map(|t| t.to_string()).collect()), ..all() };
        assert_eq!(ids(&list, ready(&["s2"]), SortBy::Title, false), ["wl/x/e"]);
        assert_eq!(ids(&list, ready(&["s2", "s2:x"]), SortBy::Title, false), ["s2/x/c", "wl/x/e"]);
    }

    #[test]
    fn sizes_as_in_the_catalog() {
        use wusel_catalog::{MapEntry, random_maps};
        for (game, name) in [(wusel_match::GameId::S2, "s2"), (wusel_match::GameId::S4, "s4")] {
            for size in [0, 40, 96, 97, 144, 145, 192, 193, 384, 385, 576, 577, 768, 769, 1024] {
                let theirs = MapEntry { width: size, height: size, ..random_maps(game) };
                assert_eq!(entry(&format!("{name}/x/y"), "", size).size_class(), theirs.size_class(), "{name} {size}");
            }
        }
    }

    #[test]
    fn numbers_in_titles() {
        let mut list = ["a10", "a2", "a", "b", "a02b", "a2a"];
        list.sort_by(|a, b| natural(a, b));
        assert_eq!(list, ["a", "a2", "a2a", "a02b", "a10", "b"]);
    }
}
