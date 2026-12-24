// SPDX-License-Identifier: GPL-3.0-or-later

//! What is on the screen in words, for whoever asks what the buttons do.

use crate::{
    game::{Action, Game},
    geom::Rect,
    item::Act,
    ui::Ui,
    window::{Topic, Window},
    windows::post,
    words::Word,
};

/// Something that has a name.
#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    /// In the interface's own pixels, from the corner of the view. Nothing there: only words.
    pub at: Rect,
    pub name: String,
    /// More about it, from the game's own help.
    pub note: String,
}

/// The name of the window in front and everything in it that has a name, then the bar.
pub fn told(ui: &Ui, game: &dyn Game) -> (String, Vec<Told>) {
    let cx = ui.ctx(game);
    let mut out = Vec::new();
    let mut add = |at: Rect, name: &str, note: &str| {
        if !name.trim().is_empty() {
            out.push(Told { at, name: name.trim().replace('\n', " "), note: note.trim().into() });
        }
    };
    let mut title = String::new();
    if let Some(shown) = ui.shown(game).pop() {
        title = shown.placed.title.trim().into();
        // what the game itself says about this window comes first
        let help = shown.placed.items.iter().find_map(|i| match i.act {
            Act::Open(Window::Help(topic)) => Some(topic),
            _ => None,
        });
        let text = help.and_then(|topic| match topic {
            Topic::Building(b) => cx.texts().building_help(b),
            Topic::Number(n) => cx.texts().help(n),
            Topic::Economy => Some(cx.own(Word::EconomyHelp)),
        });
        if let Some(text) = text {
            add(Rect::default(), &title, text);
        }
        for i in &shown.placed.items {
            add(i.at.moved(shown.at.x, shown.at.y), &i.tip, "");
        }
    }
    for (n, i) in ui.bar(game).iter().enumerate() {
        // (the first game's buttons have no names)
        let nameless = match (n, &i.act) {
            (_, Act::Game(Action::Help)) => continue,
            (_, Act::Game(Action::ToggleAid)) => Word::PlacesButton,
            (0, _) => Word::PlaceButton,
            (1, _) => Word::PullDownButton,
            (2, _) => Word::MapButton,
            (3, _) => Word::StatisticsButton,
            (4, _) => Word::SettingsButton,
            (5, _) => Word::MessageButton,
            _ => Word::BackButton,
        };
        add(i.at, if i.tip.is_empty() { cx.own(nameless) } else { &i.tip }, "");
    }
    (title, out)
}

/// The messages in words with their time in seconds, the oldest first.
pub fn letters(ui: &Ui, game: &dyn Game) -> Vec<(u32, String)> {
    let cx = ui.ctx(game);
    let mut all = game.messages();
    all.sort_by_key(|m| (m.time, m.id));
    all.iter().map(|m| (m.time, post::words_of(&cx, &m.news).trim().replace('\n', " "))).collect()
}
