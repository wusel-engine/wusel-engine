// SPDX-License-Identifier: GPL-3.0-or-later

//! A newer version of the program. The page `update` comes before the start page: what the version
//! brings, how much of it is here, and a way past it that is always open; then the program starts
//! again by itself. One that comes while somebody is in the menu says so in a window over the start
//! page, once; after "later" a line there leads to the page `news`.

use crate::{
    menu::{Menu, Over, Question, TOLD, Then},
    out::Out,
    words::plain,
    world::*,
};
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    points::REST,
    ui::{Place, Ui},
};

/// So many of its points stand in the window over the start page, and so long is each of them there.
const POINTS: usize = 2;
const LONG: usize = 170;

/// So many lines stand on the page with the help.
const NEWEST: usize = 3;

/// Whether the version `a` came after `b`.
pub(super) fn after(a: &str, b: &str) -> bool {
    let numbers = |v: &str| v.split(['.', '-', '+']).map_while(|n| n.parse::<u64>().ok()).collect::<Vec<_>>();
    numbers(a) > numbers(b)
}

/// What a version is called in a heading: those that are made to be tried say so.
fn title_of(version: &str) -> &'static str {
    if version.contains('-') { "update-title-test" } else { "update-title" }
}

/// The beginning of a long sentence, in whole words.
fn brief(line: &str) -> String {
    let Some((end, _)) = line.char_indices().nth(LONG) else { return line.into() };
    // (Chinese has no spaces between its words)
    let cut = line[..end].rfind(' ').filter(|at| *at > end / 2).unwrap_or(end);
    format!("{}…", line[..cut].trim_end_matches([' ', ',', ';', ':', '.']))
}

/// A point without what goes into detail: whole sentences up to that length, at least the first.
fn sentences(line: &str) -> &str {
    // (behind "e. g. " and "z. B. " the sentence goes on)
    let word = |before: &str| before.chars().rev().take_while(|c| c.is_alphanumeric() || ")”“»\"".contains(*c)).count() > 1;
    let ends = |(at, c): (usize, char)| {
        let (end, rest) = (at + c.len_utf8(), &line[at + c.len_utf8()..]);
        let next = rest.strip_prefix(' ').and_then(|r| r.chars().next());
        let over = match c {
            '。' => !rest.is_empty(),
            '.' | '!' | '?' => word(&line[..at]) && next.is_some_and(|n| !n.is_lowercase()),
            _ => false,
        };
        over.then_some(end)
    };
    if line.chars().count() <= LONG {
        return line;
    }
    let all: Vec<usize> = line.char_indices().filter_map(ends).collect();
    let fits = all.iter().rev().find(|end| line[..**end].chars().count() <= LONG);
    fits.or(all.first()).map_or(line, |end| &line[..*end])
}

impl Menu {
    /// What the versions after this one bring, the most important first.
    fn coming(&self) -> Vec<&String> {
        let w = &self.world;
        let coming = w.news.iter().filter(|n| after(&n.version, &w.version));
        let mut points: Vec<&String> = Vec::new();
        for line in coming.flat_map(|n| &n.lines) {
            if line.starts_with("• ") && !points.contains(&line) && crate::telling::is_shown(line, |g| w.offers(tag(g))) {
                points.push(line);
            }
        }
        // (in the menu for all games those that are here are played)
        let here = |g: GameId| w.games.iter().any(|f| f.tag == tag(g) && f.folder.is_some());
        let any = w.games.iter().any(|f| f.folder.is_some());
        crate::telling::sort(&mut points, |g| w.only.map_or(!any || here(g), |only| only == g));
        points
    }

    /// All of that, a point in each line; the last line says how many have no room.
    fn all_coming(&self) -> String {
        let points = self.coming().into_iter().map(|l| plain(sentences(l)));
        points.chain([self.tw("update-more", &[("n", &REST.to_string())])]).collect::<Vec<_>>().join("\n")
    }

    /// The same as the notes of a version are read, by game.
    fn all_that_comes(&self) -> String {
        let w = &self.world;
        self.brought(&w.news.iter().filter(|n| after(&n.version, &w.version)).collect::<Vec<_>>())
    }

    /// The newest version that brought something for this game, with that in a few lines: first what is about the game, then the rest.
    pub(crate) fn newest_lines(&self, g: GameId) -> Option<(&str, String)> {
        use crate::telling::{Change, Part, change};
        let here = self.world.news.iter().filter(|n| !after(&n.version, &self.world.version));
        let of = |n: &News| {
            let read = || n.lines.iter().filter_map(|l| l.strip_prefix("• ")).map(|l| change(l, l, None, None)).collect();
            let all: Vec<Change> = if n.changes.is_empty() { read() } else { n.changes.clone() };
            let part = |p: Part| all.iter().filter(move |c| c.part == p).map(|c| format!("• {}", plain(&brief(&c.text))));
            let lines: Vec<String> = part(Part::Game(g)).chain(part(Part::All)).take(NEWEST).collect();
            (!lines.is_empty()).then(|| lines.join("\n"))
        };
        here.filter_map(|n| Some((n.version.as_str(), of(n)?))).next()
    }

    /// The first of them, in few words.
    fn headline(&self) -> String {
        let points = self.coming();
        let more = points.len().saturating_sub(POINTS);
        let mut lines: Vec<String> = points.iter().take(POINTS).map(|l| plain(&brief(l))).collect();
        if more > 0 {
            lines.push(self.tw("update-more", &[("n", &more.to_string())]));
        }
        lines.join("\n")
    }

    pub(crate) fn update(&self) -> Page {
        let w = &self.world;
        let version = w.update.version().unwrap_or_default();
        let (part, now) = match &w.update {
            Update::Loading(_, part) => (*part, "update-loading"),
            Update::Ready(_) => (1.0, "update-starts"),
            _ => (0.0, "update-loading"),
        };
        let bar = Item { progress: Some(part), note: format!("{:.0} %", part * 100.0).into(), ..Item::new(self.id("update-bar"), &self.t(now)) };
        // (most have it in a few seconds: what they would miss is offered only when it takes longer; "back" goes past it at once)
        let play = w.update_waits.then(|| Item { name: self.tw("update-play", &[("old", &w.version)]).into(), ..self.small("play", "update", Some(Sign::Play)) });
        Page::new("update", "update", &self.t("update"))
            .with("story", Body::Story { title: self.tw(title_of(version), &[("version", version)]).into(), text: self.all_coming().into(), pic: None })
            .with("act", Body::Items(Items::new("update-act", std::iter::once(bar).chain(play).collect())))
            .first("play")
    }

    /// Nobody has to be told about the version that is there any more: a line on the start page is enough.
    pub fn put_off_update(&mut self) {
        self.at.put_off = self.world.update.version().map(String::from);
    }

    /// Somebody does not want to wait for it. (It goes on loading, and the next start has it.)
    pub(crate) fn play_old(&mut self) {
        self.put_off_update();
        self.out(Out::PlayOld);
    }

    /// A newer version came while somebody was here: a window over the start page says so. Once for
    /// each version, and only where nothing else is going on.
    pub fn tell_update(&mut self, ui: &mut Ui) {
        let w = &self.world;
        let Some(version) = w.update.version().filter(|_| w.is_new()).map(String::from) else { return };
        if self.page() != "start" || !self.sheets.is_empty() || w.first || self.at.put_off.as_ref() == Some(&version) {
            return;
        }
        let yes = if matches!(w.update, Update::There(_)) { "update-load" } else { "restart" };
        let (text, all) = (self.headline(), self.all_that_comes());
        let all = (self.coming().len() > POINTS).then_some(all);
        let q = Question { id: TOLD.into(), title: self.tw(title_of(&version), &[("version", &version)]), text, all, ..self.question("", "", &["later", yes]) };
        self.at.put_off = Some(version);
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Update));
    }

    /// Yes, now.
    pub(crate) fn take_update(&mut self, ui: &mut Ui) {
        match &self.world.update {
            Update::Ready(_) => self.out(Out::RestartNow),
            Update::There(version) => {
                (self.at.put_off, self.world.update) = (Some(version.clone()), Update::Loading(version.clone(), 0.0));
                self.out(Out::LoadUpdate);
                self.open(ui, "update");
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_sentences() {
        assert_eq!(sentences("• One menu. For all"), "• One menu. For all");
        let first = format!("• The land{}.", " and more land".repeat(8));
        assert_eq!(sentences(&format!("{first} It goes on, e. g. For a long time{}.", " and longer".repeat(9))), first);
        // the first one stays whole, however long it is
        let long = format!("• The land{}.", " and more land".repeat(20));
        assert_eq!(sentences(&long), long);
        assert_eq!(sentences(&format!("{long} Then this.")), long);
        let odd = format!("• With z. B. Karten, version 0.5.12 and{}", " more land".repeat(20));
        assert_eq!(sentences(&odd), odd);
        let chinese = format!("• {}。", "字".repeat(100));
        assert_eq!(sentences(&format!("{chinese}{}。", "字".repeat(100))), chinese);
    }

    #[test]
    fn short_and_in_order() {
        assert!(after("0.5.10", "0.5.9") && after("1.0", "0.9.99") && !after("0.5.9", "0.5.9") && !after("0.4.300", "0.5.1"));
        // a test version lies between two finished ones
        assert!(after("0.5.9-3", "0.5.9") && after("0.5.9-10", "0.5.9-3") && after("0.5.10", "0.5.9-10") && !after("0.5.9", "0.5.9-3"));
        assert_eq!(brief("• One menu"), "• One menu");
        let long = brief(&"many words, ".repeat(30));
        assert!(long.ends_with("words…") || long.ends_with("many…"), "{long}");
        assert!(long.chars().count() <= LONG + 1);
        assert_eq!(brief(&"字".repeat(200)).chars().count(), LONG + 1);
    }
}
