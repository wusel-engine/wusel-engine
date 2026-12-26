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
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Place, Ui},
};

/// So many of its points are read out, and so long each of them.
const POINTS: usize = 2;
const LONG: usize = 170;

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

impl Menu {
    /// What the versions after this one bring, in few words.
    fn headline(&self) -> String {
        let coming = self.world.news.iter().filter(|n| after(&n.version, &self.world.version));
        let mut points: Vec<&String> = Vec::new();
        for line in coming.flat_map(|n| &n.lines) {
            if line.starts_with("• ") && !points.contains(&line) {
                points.push(line);
            }
        }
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
        let bar = Item { progress: Some(part), locked: true, note: format!("{:.0} %", part * 100.0).into(), ..Item::new(self.id("update-bar"), &self.t(now)) };
        let play = Item { name: self.tw("update-play", &[("old", &w.version)]).into(), ..self.small("play", "update", Some(Sign::Play)) };
        Page::new("update", "update", &self.t("update"))
            .with("story", Body::Story { title: self.tw(title_of(version), &[("version", version)]).into(), text: self.headline().into(), pic: None })
            .with("act", Body::Items(Items::new("update-act", vec![bar, play])))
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
        let text = self.headline();
        let q = Question { id: TOLD.into(), title: self.tw(title_of(&version), &[("version", &version)]), text, ..self.question("", "", &["later", yes]) };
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
