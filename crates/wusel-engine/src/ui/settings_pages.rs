// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages of the settings during a match (containers 36 to 39) where they differ from the
//! game's files: switches that do nothing here are gone, those for messages stand closer and
//! say more (option `message_kinds`), and there is a page of our own with what is worth changing
//! while one plays. All of it is made of the game's own pictures and letters.

use super::{Ui, UiEvent};
use crate::painter::own_control;
use crate::text::TextRenderer;
use crate::warnings::{self, Wishes};
use wusel_formats::guidat::{Container, Control, GuiDat};
use wusel_game::ids::good;
use wusel_options::Kind;

const BAR: usize = 7;
const GRAPHICS: usize = 36;
const SOUND: usize = 37;
const GAME: usize = 38;
const MESSAGES: usize = 39;
/// Our page: a number that the game's files do not have.
pub(super) const OWN: usize = 90;

/// Its tab, and where the tabs stand: alone and with it.
const TAB: u16 = 60_050;
const TABS: [(u16, u16, u16); 4] = [(1021, 10, 6), (1022, 49, 36), (1023, 108, 88), (1024, 152, 152)];
/// A little settler.
const TAB_PICTURES: (u16, u16) = (16, 17);

const CHECK: (u16, u16) = (216, 217);
const ON: (u16, u16) = (518, 519);

/// Controls of our page: its title, then a switch and its words per option.
const TITLE: u16 = 60_060;
const FIRST: u16 = 60_061;

/// The options on it, by their keys, the most important first. (Those that are not there yet, or not
/// on this machine, are left out, and so are the last ones if the words of a language are too long.)
const WHILE_PLAYING: [&str; 8] =
    ["clock", "menu_names", BELOW, "house_signs", "ranges", "attack_marks", "placement_preview", "side_columns"];
/// The one that needs a high window.
const BELOW: &str = "stock_view";
/// Where the page has room for them, and how far they stand apart at most and at least.
const LIST: std::ops::Range<u16> = 42..345;
const GAPS: std::ops::RangeInclusive<u16> = 3..=8;

/// The voice chat, which this engine does not have, with its two volumes, and the player's own
/// music, which is among all settings.
const SILENT: [u16; 11] = [1222, 1223, 1224, 1225, 1227, 1228, 1229, 1230, 1231, 1232, 1233];

/// Controls of the messages' page that the files do not have: traces of ore, and what can be
/// found, once for places for mines and once for traces.
const TRACES: u16 = 60_100;
const TRACES_WORDS: u16 = 60_101;
const FINDS: u16 = 60_102;
const ORES: [u8; warnings::ORES] = [good::COAL, good::IRONORE, good::GOLDORE, good::SULFUR, good::STONE];

/// Switches with their words, and what they are about.
const BATTLE: (u16, u16, u32) = (1204, 1183, 0x300);
const LOSS: (u16, u16, u32) = (1203, 1184, 0x500);
const RESOURCES: (u16, u16, u32) = (1198, 1189, 0x3_0000);
const TOOLS: (u16, u16, u32) = (1197, 1190, 0x5_0000);
const HOUSES: (u16, u16, u32) = (1196, 1191, 0x9_0000);
const FOUND: (u16, u16, u32) = (1195, 1192, warnings::kind::FOUND);
const SITES: (u16, u16, u32) = (1194, 1193, warnings::kind::SITE);
/// Nothing is ever said about these: a game to be saved, the network, land that is lost, enemies
/// and thieves in sight, a house that was sabotaged.
const EMPTY: [(u16, u16); 6] = [(1206, 1181), (1205, 1182), (1202, 1185), (1201, 1186), (1200, 1187), (1199, 1188)];
const LINES: [u16; 3] = [1207, 1208, 1209];
/// The pictures of the groups.
const PICTURES: [u16; 4] = [1210, 1212, 1213, 1211];

/// The letters of the words beside a switch, and the room for them, beside a picture and without.
const FONT: u8 = 7;
const ROOM: [u16; 2] = [155, 128];

/// A switch on the page of the messages.
struct Row {
    ids: (u16, u16),
    words: String,
    on: bool,
    /// Which of the pictures of what can be found stand below it.
    finds: Option<u16>,
}

pub(super) fn add(dat: &mut GuiDat) {
    let Some(like) = dat.containers.get(GAME).and_then(Option::as_ref) else { return };
    let page = Container { index: OWN, controls: Vec::new(), ..like.clone() };
    dat.containers.resize_with(OWN + 1, || None);
    dat.containers[OWN] = Some(page);
    if let Some(bar) = dat.containers[BAR].as_mut() {
        let group = bar.controls.first().map_or(0, |k| k.group);
        bar.controls.push(Control { group, ..own_control(TAB, [125, 5, 24, 32], 2, TAB_PICTURES) });
    }
    if let Some(page) = dat.containers[MESSAGES].as_mut() {
        page.controls.push(own_control(TRACES_WORDS, [40, 290, ROOM[0], 20], 4, (0, 0)));
        page.controls.push(own_control(TRACES, [20, 292, 20, 20], 3, CHECK));
        for i in 0..2 * ORES.len() as u16 {
            page.controls.push(own_control(FINDS + i, [20, 0, 32, 32], 3, (0, 0)));
        }
    }
}

impl Ui {
    /// Moves a control of a page.
    pub(super) fn place(&mut self, c: usize, id: u16, [x, y, width, height]: [u16; 4]) -> Option<&mut Control> {
        let page = self.dat.containers.get_mut(c)?.as_mut()?;
        let k = page.controls.iter_mut().find(|k| k.id == id)?;
        (k.x, k.y, k.width, k.height) = (x, y, width, height);
        Some(k)
    }

    /// How many lines these words take.
    fn lines(&mut self, words: &str, room: u16) -> u16 {
        // (as they are drawn: from word to word, with two pixels free at either side)
        let room = f32::from(room) - 4.0;
        let space = self.text.line_width(" ", FONT);
        let (mut lines, mut at) = (1, 0.0);
        for word in words.split(' ') {
            let wide = self.text.line_width(word, FONT);
            if at > 0.0 && at + space + wide > room {
                lines += 1;
                at = wide;
            } else {
                at += if at > 0.0 { space + wide } else { wide };
            }
        }
        lines
    }

    /// Words beside a switch, in as many lines as they need. How high that is.
    fn words(&mut self, c: usize, id: u16, words: String, [x, y, room]: [u16; 3]) -> u16 {
        let lines = self.lines(&words, room);
        let line = TextRenderer::line_height(FONT) as u16;
        let high = lines * line;
        // (one line stands in the middle of its switch)
        let top = if lines == 1 { y + (20 - line.min(20)) / 2 } else { y };
        if let Some(k) = self.place(c, id, [x, top, room, high]) {
            k.text_format = 0;
        }
        self.set_hidden(c, id, false);
        self.set_text(c, id, words);
        (high + top - y).max(20)
    }

    /// The tabs of the settings, with that of our page if there is a way to all settings.
    pub(super) fn fill_settings_bar(&mut self) {
        let modern = self.is_modern();
        let ours = crate::options::may_open_settings() || modern;
        for (id, alone, beside) in TABS {
            let bar = self.dat.containers[BAR].as_mut();
            if let Some(k) = bar.and_then(|b| b.controls.iter_mut().find(|k| k.id == id)) {
                k.x = if ours { beside } else { alone };
            }
        }
        if let Some(k) = self.ctl(BAR, TAB) {
            k.hidden = !ours;
            k.tip = Some(if modern { tr!("ui-surface") } else { tr!("ui-settings-playing") });
        }
        if !ours && self.is_open(OWN) {
            self.open_page(GRAPHICS);
        }
    }

    pub(super) fn settings_tab(&mut self, id: u16) -> bool {
        if id == TAB {
            self.open_page(OWN);
        }
        id == TAB
    }

    /// The tab of our page is the chosen one.
    pub(super) fn press_settings_tab(&mut self) {
        self.press_radio(BAR, TAB);
    }

    /// Our page: a switch per option; those with more than two choices go on to the next.
    pub(super) fn fill_own_page(&mut self) {
        // (with fewer pages it has something else: `modern.rs`)
        if self.is_modern() {
            if let Some(page) = self.dat.containers[OWN].as_mut() {
                page.controls.clear();
            }
            return;
        }
        let mut rows = Vec::new();
        for (i, key) in WHILE_PLAYING.iter().enumerate() {
            let Some(o) = crate::options::find(key).filter(|o| crate::options::offered(o)) else { continue };
            let (id, value) = (FIRST + 2 * i as u16, crate::options::value(key));
            let name = tr!(&o.name_key());
            let switch = o.kind == Kind::Switch;
            let text = if switch { name.clone() } else { format!("{name}: {}", crate::options::label(o, value)) };
            let high = (self.lines(&text, ROOM[0]) * TextRenderer::line_height(FONT) as u16).max(20);
            let mut about = tr!(&o.desc_key());
            if *key == BELOW && self.no_room_below() {
                about = format!("{} {about}", tr!("ui-side-block-no-room"));
            }
            rows.push((id, high, text, switch.then_some(value != 0), name, about));
        }
        // (closer together where the words are long, and none on the frame)
        let whole = |n: usize, gap: u16| rows[..n].iter().map(|r| r.1 + gap).sum::<u16>().saturating_sub(gap);
        let fits = |n: usize, gap: u16| whole(n, gap) <= LIST.end - LIST.start;
        let many = (0..=rows.len()).rev().find(|n| fits(*n, *GAPS.start())).unwrap_or(0);
        let gap = GAPS.rev().find(|gap| fits(many, *gap)).unwrap_or(*GAPS.start());
        rows.truncate(many);
        let mut all = vec![Control { font: 1, ..own_control(TITLE, [13, 10, 180, 20], 4, (0, 0)) }];
        let mut y = LIST.start;
        let mut tops = Vec::new();
        for (id, high, _, on, ..) in &rows {
            // (a click on the words counts as well: the switch lies over them)
            all.push(own_control(id + 1, [40, y, ROOM[0], 20], 4, (0, 0)));
            all.push(own_control(*id, [16, y, 180, 20], if on.is_some() { 3 } else { 0 }, if on.is_some() { CHECK } else { ON }));
            tops.push(y);
            y += high + gap;
        }
        if let Some(page) = self.dat.containers[OWN].as_mut() {
            page.controls = all;
        }
        self.set_text(OWN, TITLE, tr!("ui-settings-playing"));
        for ((id, _, text, on, name, about), y) in rows.into_iter().zip(tops) {
            let high = self.words(OWN, id + 1, text, [40, y, ROOM[0]]);
            self.place(OWN, id, [16, y, 180, high]);
            if let Some(k) = self.ctl(OWN, id) {
                // (a button is pressed as long as it is held)
                k.pressed = on.unwrap_or(k.pressed);
                (k.tip, k.about) = (Some(name), Some(about));
            }
        }
    }

    /// The next choice of the option behind this switch.
    pub(super) fn own_page_action(&mut self, id: u16) -> Option<UiEvent> {
        let key = *WHILE_PLAYING.get(usize::from(id.checked_sub(FIRST)?) / 2)?;
        let next = crate::options::step(crate::options::find(key)?, crate::options::value(key), 1);
        crate::options::choose([(key, next)]);
        if key == BELOW {
            self.tell_room_below();
        }
        Some(UiEvent::Clicked)
    }

    /// Nothing comes where the window ends before it: the messages say why, as long as it is so.
    pub(super) fn tell_room_below(&mut self) {
        let name = crate::options::find(BELOW).map_or_else(String::new, |o| tr!(&o.name_key()));
        let text = format!("{name}: {}", tr!("ui-side-block-no-room"));
        if self.no_room_below() {
            self.push_state(text);
        } else {
            self.take_state(&text);
        }
    }

    /// The volumes stay, the rest of the page is for things that are not here.
    pub(super) fn tidy_sound_page(&mut self) {
        for id in SILENT {
            self.set_hidden(SOUND, id, true);
        }
    }

    /// The switches say what they do.
    pub(super) fn explain_game_page(&mut self) {
        let hints = [
            ("GUI_ETT_TT", tr!("ui-switch-explain")),
            ("GUI_SCROLLING_TT", tr!("ui-switch-edge")),
            ("GUI_SHOWMESSAGES_TT", tr!("ui-switch-messages")),
        ];
        for (name, hint) in hints {
            let Some(k) = self.by_tip(GAME, name).filter(|k| matches!(k.kind, 1 | 3)) else { continue };
            if let Some(s) = self.ctl(GAME, k.id) {
                s.tip = Some(hint);
            }
        }
    }

    /// The page of the messages: a switch for all that something is ever said about.
    pub(super) fn fill_message_page(&mut self) {
        let wishes = Wishes::now();
        let row = |ui: &Self, (switch, words, kind): (u16, u16, u32), text: u16| Row {
            ids: (switch, words),
            words: ui.text_id(text),
            on: wishes.is_on(kind),
            finds: None,
        };
        let mut groups = vec![
            vec![row(self, BATTLE, 904), row(self, LOSS, 918)],
            vec![row(self, RESOURCES, 911), row(self, TOOLS, 912), row(self, HOUSES, 914)],
        ];
        groups.push(match wishes.finds() {
            None => vec![row(self, FOUND, 916)],
            Some(finds) => vec![
                Row { words: tr!("ui-messages-sites"), ..row(self, SITES, 781) },
                Row { words: tr!("ui-messages-mines"), on: finds & warnings::MINES != 0, finds: Some(0), ids: (FOUND.0, FOUND.1) },
                Row { words: tr!("ui-messages-traces"), on: finds & warnings::TRACES != 0, finds: Some(ORES.len() as u16), ids: (TRACES, TRACES_WORDS) },
            ],
        });
        let title = self.text_id(910);
        self.set_text(MESSAGES, 1180, title);
        let known = [SITES, FOUND].map(|s| (s.0, s.1));
        for (switch, words) in EMPTY.into_iter().chain(known).chain([(TRACES, TRACES_WORDS)]) {
            self.set_hidden(MESSAGES, switch, true);
            self.set_hidden(MESSAGES, words, true);
        }
        for id in LINES.into_iter().chain(PICTURES).chain((0..2 * ORES.len() as u16).map(|i| FINDS + i)) {
            self.set_hidden(MESSAGES, id, true);
        }
        let mut y = 40;
        for (g, group) in groups.into_iter().enumerate() {
            if g > 0 {
                self.place(MESSAGES, LINES[g - 1], [60, y + 3, 113, 5]);
                self.set_hidden(MESSAGES, LINES[g - 1], false);
                y += 12;
            }
            self.place(MESSAGES, PICTURES[g + 1], [172, y, 20, 20]);
            self.set_hidden(MESSAGES, PICTURES[g + 1], false);
            for (i, row) in group.into_iter().enumerate() {
                let (switch, words) = row.ids;
                self.place(MESSAGES, switch, [20, y, 20, 20]);
                self.set_hidden(MESSAGES, switch, false);
                self.set_pressed(MESSAGES, switch, row.on);
                y += self.words(MESSAGES, words, row.words, [40, y, ROOM[usize::from(i == 0)]]);
                if let Some(first) = row.finds {
                    y += 2;
                    self.fill_finds(first, y, wishes.finds().unwrap_or_default());
                    y += 34;
                }
            }
        }
    }

    /// The pictures of what can be found, in a row: `first` is 0 for places for mines.
    fn fill_finds(&mut self, first: u16, y: u16, finds: u16) {
        for (i, ore) in (0..).zip(ORES) {
            let id = FINDS + first + i;
            self.place(MESSAGES, id, [21 + i * 34, y, 32, 32]);
            let pictures = self.good_button.get(&ore).copied();
            let pictures = pictures.or_else(|| self.good_icon.get(&ore).map(|&p| (p, p)));
            let name = self.good_name(ore);
            if let Some(k) = self.ctl(MESSAGES, id) {
                k.hidden = pictures.is_none();
                k.image = pictures;
                k.shown = Some(super::guise::Shown::Good(ore));
                k.pressed = finds >> (first + i) & 1 != 0;
                k.tip = Some(name);
            }
        }
    }

    /// A click on that page.
    pub(super) fn message_page_action(&mut self, id: u16) -> Option<UiEvent> {
        let mut wishes = Wishes::now();
        let all = [BATTLE, LOSS, RESOURCES, TOOLS, HOUSES, SITES, FOUND];
        let ores = 2 * ORES.len() as u16;
        if let Some(i) = id.checked_sub(FINDS).filter(|&i| i < ores) {
            wishes.turn_finds(1 << i);
        } else if id == TRACES {
            wishes.turn_finds(warnings::TRACES);
        } else if id == FOUND.0 && wishes.finds().is_some() {
            wishes.turn_finds(warnings::MINES);
        } else {
            wishes.turn(all.iter().find(|s| s.0 == id)?.2);
        }
        wishes.keep();
        self.filter_messages();
        Some(UiEvent::Clicked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of the messages' page stand beside its pictures and inside of the page, whatever
    /// the language (with the installed game only, in the languages that it has).
    #[test]
    fn words_and_pictures_have_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            ui.open_container(BAR);
            ui.open_container(MESSAGES);
            ui.fill_message_page();
            check(&ui, MESSAGES, tribe);
            ui.open_container(OWN);
            for (lang, _) in crate::tr::CATALOGS {
                crate::tr::SPOKEN.set(Some(lang));
                for every in 0..=3 {
                    crate::options::EVERY.set(Some(every));
                    ui.fill_own_page();
                    check(&ui, OWN, tribe);
                    let rows = ui.container(OWN).unwrap().controls.len() / 2;
                    // (at most the last one has no room, where words are long)
                    let least = WHILE_PLAYING.len() - usize::from(!["en", "de"].contains(&lang));
                    assert!(rows >= least, "tribe {tribe}, {lang}, values {every}: room for {rows} only");
                }
            }
            crate::options::EVERY.set(None);
            crate::tr::SPOKEN.set(None);
        }
    }

    /// Where the window ends before what stands below the panel, the page and the messages say so
    /// (with the installed game only).
    #[test]
    fn it_says_what_has_no_room() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.open_container(OWN);
        crate::tr::SPOKEN.set(Some("en"));
        let why = tr!("ui-side-block-no-room");
        let row = FIRST + 2 * WHILE_PLAYING.iter().position(|k| *k == BELOW).unwrap() as u16;
        // (the overview, the bar, both, nothing, the block of numbers)
        for (high, missing) in [(600, [true, false, true, false, true]), (700, [true, false, true, false, false]), (768, [false; 5]), (1080, [false; 5])] {
            ui.screen = (1067, high);
            for (value, missing) in missing.into_iter().enumerate() {
                crate::options::EVERY.set(Some(value as i32));
                ui.fill_own_page();
                ui.tell_room_below();
                let about = ui.ctl_ref(OWN, row).and_then(|k| k.about.clone()).unwrap();
                assert_eq!(about.starts_with(&why), missing, "value {value}, {high} high: {about}");
                assert_eq!(ui.script.messages.iter().any(|m| m.text.ends_with(&why)), missing, "value {value}, {high} high");
            }
        }
        crate::options::EVERY.set(None);
        crate::tr::SPOKEN.set(None);
    }

    fn check(ui: &Ui, c: usize, tribe: u8) {
        let page = ui.container(c).unwrap();
        let shown = |k: &&Control| !ui.ctl_ref(c, k.id).is_some_and(|s| s.hidden);
        let seen: Vec<&Control> = page.controls.iter().filter(shown).collect();
        for k in &seen {
            assert!(k.x + k.width <= 200 && k.y + k.height <= 345, "tribe {tribe}, page {c}: {} at {},{}", k.id, k.x, k.y);
        }
        let words = seen.iter().filter(|k| k.kind == 4);
        for (w, k) in words.flat_map(|w| seen.iter().filter(|k| k.kind != 4 && k.width <= 40).map(move |k| (w, k))) {
            let apart = k.x >= w.x + w.width || k.x + k.width <= w.x || k.y >= w.y + w.height || k.y + k.height <= w.y;
            assert!(apart, "tribe {tribe}, page {c}: words {} and picture {}", w.id, k.id);
        }
    }
}
