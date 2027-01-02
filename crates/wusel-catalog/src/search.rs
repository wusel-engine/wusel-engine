// SPDX-License-Identifier: GPL-3.0-or-later

//! Searching and sorting the maps.

use crate::{Land, Language, MapEntry, What};
use std::cmp::Ordering;
use std::ops::RangeInclusive;
use wusel_match::GameId;

/// Empty or `None` = everything.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filter {
    /// Words that all have to be in the name, the author or the file's name.
    pub text: String,
    pub games: Vec<GameId>,
    /// Number of start positions. Random maps fit if they can have one of them.
    pub players: Option<RangeInclusive<u8>>,
    pub sizes: Vec<SizeClass>,
    pub lands: Vec<Land>,
    /// `Some(true)`: only maps with a sea; `Some(false)`: only the others.
    pub sea: Option<bool>,
    /// `Some(true)`: only maps for one person; `Some(false)`: only the others.
    pub single_player: Option<bool>,
    /// The language of our own texts, for searching "random map".
    pub language: Language,
}

/// Sizes that mean the same in all games, from the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    /// Up to 384 x 384 points of Settlers III and IV, 96 x 96 of II.
    Small,
    /// Up to 576 x 576, 144 x 144.
    Medium,
    /// Up to 768 x 768, 192 x 192.
    Large,
    Huge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortBy {
    #[default]
    Name,
    Size,
    Players,
}

impl MapEntry {
    fn area(&self) -> u64 {
        let (w, h) = self.extent();
        w as u64 * h as u64
    }

    /// `None` for random maps.
    pub fn size_class(&self) -> Option<SizeClass> {
        let class = [(384, SizeClass::Small), (576, SizeClass::Medium), (768, SizeClass::Large)];
        let area = self.area();
        let found = class.iter().find(|(n, _)| area <= n * n).map_or(SizeClass::Huge, |c| c.1);
        (area > 0).then_some(found)
    }
}

/// Numbers of the maps that fit, in order. Equal ones are sorted by name.
pub fn find(maps: &[MapEntry], filter: &Filter, by: SortBy, descending: bool) -> Vec<usize> {
    let words: Vec<String> = fold(&filter.text).split_whitespace().map(String::from).collect();
    let mut found: Vec<(usize, String)> = Vec::new();
    for (i, m) in maps.iter().enumerate() {
        let name = fold(&m.name.show(filter.language));
        if fits(m, filter) && has_words(m, &name, &words) {
            found.push((i, name));
        }
    }
    found.sort_by(|(a, name_a), (b, name_b)| {
        let (a, b) = (&maps[*a], &maps[*b]);
        let first = match by {
            SortBy::Name => Ordering::Equal,
            SortBy::Size => a.area().cmp(&b.area()),
            SortBy::Players => a.players.cmp(&b.players),
        };
        let names = natural(name_a, name_b).then(a.game.cmp(&b.game));
        // names stay in order when the numbers are turned around
        match (by, descending) {
            (SortBy::Name, true) => names.reverse(),
            (_, true) => first.reverse().then(names),
            (_, false) => first.then(names),
        }
    });
    found.into_iter().map(|(i, _)| i).collect()
}

fn fits(m: &MapEntry, f: &Filter) -> bool {
    let players = |wanted: &RangeInclusive<u8>| match &m.what {
        What::File(_) => wanted.contains(&m.players),
        What::Random(r) => r.players.start() <= wanted.end() && wanted.start() <= r.players.end(),
    };
    (f.games.is_empty() || f.games.contains(&m.game))
        && f.players.as_ref().is_none_or(players)
        && (f.sizes.is_empty() || m.size_class().is_none_or(|s| f.sizes.contains(&s)))
        // a random map can become any land
        && (f.lands.is_empty() || matches!(m.what, What::Random(_)) || m.land.is_some_and(|l| f.lands.contains(&l)))
        && f.sea.is_none_or(|s| matches!(m.what, What::Random(_)) || m.sea == Some(s))
        && f.single_player.is_none_or(|s| s == m.single_player)
}

fn has_words(m: &MapEntry, name: &str, words: &[String]) -> bool {
    if words.iter().all(|w| name.contains(w)) {
        return true;
    }
    let author = fold(m.author.as_deref().unwrap_or(""));
    let file = m.path().and_then(|p| p.file_stem()).map(|s| fold(&s.to_string_lossy())).unwrap_or_default();
    words.iter().all(|w| [name, &author, &file].iter().any(|t| t.contains(w)))
}

/// Lower case without accents, so that "agypten" finds "Ägypten".
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        let plain = match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => "a",
            'æ' => "ae",
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => "c",
            'ď' | 'đ' | 'ð' => "d",
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => "e",
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => "g",
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => "i",
            'ł' | 'ĺ' | 'ļ' | 'ľ' => "l",
            'ñ' | 'ń' | 'ņ' | 'ň' => "n",
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => "o",
            'œ' => "oe",
            'ŕ' | 'ř' => "r",
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => "s",
            'ß' => "ss",
            'ţ' | 'ť' | 'ț' => "t",
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => "u",
            'ý' | 'ÿ' => "y",
            'ź' | 'ż' | 'ž' => "z",
            // accents standing alone after their letter
            '\u{300}'..='\u{36f}' => "",
            '’' | '‘' | '`' | '´' => "'",
            _ => {
                out.push(c);
                continue;
            }
        };
        out.push_str(plain);
    }
    out
}

/// Compares folded names; numbers in them by their value: "map 2" stands
/// before "map 10". Signs in front do not count.
fn natural(a: &str, b: &str) -> Ordering {
    let start = |s: &str| s.trim_start_matches(|c: char| !c.is_alphanumeric()).to_string();
    let (sa, sb) = (start(a), start(b));
    let (mut x, mut y) = (sa.chars().peekable(), sb.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let number = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut n = 0u64;
                    while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
                        n = n.saturating_mul(10).saturating_add(d.into());
                        it.next();
                    }
                    n
                };
                let order = number(&mut x).cmp(&number(&mut y));
                if order.is_ne() {
                    return order;
                }
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(&q);
                }
                x.next();
                y.next();
            }
        }
    }
}
