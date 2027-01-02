// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Game menu, saving, help and everything else that is not about the country.

use crate::{
    game::{Action, Mission, Player, Setting, Treaty},
    geom::rect,
    item::{Act, EVEN, Face, Item, Kind, Show, State, button, icon, pic, text, words},
    layout::{Layout, SMALL_BUTTON, WINDOW},
    look::{Font, Pic, PicSize},
    paint::{GREEN, GREY, YELLOW, ink},
    window::{Ctx, Topic, Window, game},
    windows::settings::slider,
    words::Word,
};
use wusel_formats_s2::content::io::{
    self,
    ButtonColor::{Green, Grey, LightGreen, Red},
};

pub fn game_menu(cx: &Ctx) -> Layout {
    let mut l = Layout::new(cx.t(155), (244, 434), WINDOW);
    let sound = cx.game.sound();
    let small = cx.is_small();
    let (w, middle) = (244, 122);
    if small {
        l.size.1 = 354;
    } else {
        let g = l.decor(10, 28, w - 20, 76);
        // (without his plume and his legs)
        let settler = button(rect(middle - 18, 2, 18, 16), Grey, Show::Pic(Pic::Io(SETTLER)), "", Act::Nothing);
        g.add(settler.face(Face::Bare));
        // the original's name and age, and then ours
        let ours = format!("Wusel Engine {}", env!("CARGO_PKG_VERSION"));
        for (i, line) in [cx.t(0), cx.t(1), cx.t(2), &ours].into_iter().enumerate() {
            let line = text(rect(0, 21 + 12 * i as i32, w - 20, 12), line, Font::Medium).center();
            g.add(if i == 3 { line.ink(ink(GREY)) } else { line });
        }
    }
    let up = if small { 80 } else { 0 };
    // Other rules' matches have no sounds of this game: the client's settings are for theirs.
    let quiet = cx.game.kinds().is_some();
    for (y, pic, name, window) in [
        (108, io::NOTE, 182, Window::Keyboard),
        (148, io::NOTE, 251, Window::ReadMe),
        (192, io::LOAD, 129, Window::Load),
        (232, io::SAVE, 128, Window::Save),
    ] {
        let g = l.group(16, y - up, w - 32, 36);
        g.add(icon(rect(0, 0, 36, 36), Grey, pic, cx.t(name), Act::Open(window)));
        // The names beside the disks are further left.
        let x = if pic == io::NOTE { 36 } else { 22 };
        g.add(text(rect(x, 1, w - 76, 36), cx.t(name).replace('\n', " "), Font::Medium).center());
    }
    if !quiet {
        let effects = if sound.effects { io::SOUND_ON } else { io::SOUND_OFF };
        let music = if sound.music { io::MUSIC_ON } else { io::MUSIC_OFF };
        let g = l.group(16, 280 - up, 210, 36);
        g.add(icon(rect(0, 0, 36, 36), Grey, effects, cx.t(220), game(Action::ToggleEffects)));
        g.add(icon(rect(41, 0, 36, 36), Grey, music, cx.t(222), game(Action::ToggleMusic)));
        // There is only one kind of music here; both lead to its window.
        for (y, name) in [(0, 188), (18, 181)] {
            let open = Act::Open(Window::Music);
            g.add(words(rect(82, y, 128, 18), Grey, cx.t(name), Font::Medium, open));
        }
        for (y, tip, setting, value) in
            [(330, 223, Setting::MusicVolume, sound.music_volume), (352, 221, Setting::EffectVolume, sound.effect_volume)]
        {
            let g = l.group(16, y - up, 211, 20);
            let tip = cx.t(tip);
            g.add(text(rect(1, 1, 120, 20), tip, Font::Medium).center());
            let ends = (38, 39, tip, tip);
            g.add(slider(cx, rect(121, 0, 90, 20), 0, ends, setting, value.min(100), 100));
        }
    }
    // (the room of the sounds is free for it)
    let leaves = cx.game.gives_up().filter(|_| quiet);
    let free = if leaves.is_some() { 105 - 44 } else { 105 };
    if let Some(e) = leaves {
        let g = l.group(16, 276 - up, w - 32, 36);
        g.add(icon(rect(0, 0, 36, 36), Grey, e.pic, &e.name, Act::Open(Window::Extra(e.page))));
        let name = cx.look.shorten(Font::Medium, &e.name, w - 76);
        g.add(text(rect(40, 1, w - 76, 36), name, Font::Medium).center());
    }
    let up = if quiet { up + free } else { up };
    let g = l.group(38, 385 - up, 168, 23);
    g.add(words(rect(0, 0, 168, 23), Red, cx.t(125), Font::Medium, Act::Open(Window::EndGame)));
    g.under = true;
    if quiet {
        l.size.1 -= free;
    }
    l
}

/// The figure above the name of the game.
const SETTLER: u16 = 30;

pub fn clock(seconds: u32) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

/// The list of saved games; `with_field` leaves room for the name.
fn saves(l: &mut Layout, cx: &Ctx, with_field: bool) {
    let small = cx.is_small();
    let w = cx.small.map_or(580, |s| s.0 - 20);
    let h = cx.small.map_or(300, |s| s.1 - 31 - 44);
    let games = cx.game.saves();
    if games.is_empty() && !with_field {
        l.group(20, 30, w, h).add(text(rect(0, 0, w, h), cx.own(Word::NoSaves), Font::Medium).center());
        return;
    }
    let rows = games
        .into_iter()
        .map(|g| {
            let mut row = vec![g.name, g.map, g.date, clock(g.time)];
            if small {
                // The date says more than the map when there is no room.
                row.remove(1);
            }
            row
        })
        .collect();
    let head = [cx.own(Word::Name), cx.t(318), cx.own(Word::Date), cx.t(319)];
    let mut head = head.map(String::from).to_vec();
    let mut widths = vec![210, 170, 120];
    if small {
        head.remove(1);
        widths = vec![w - 230, 140];
    }
    l.group(20, 30, w, h).add(Item::new(rect(0, 0, w, h), Kind::List { head, widths, rows }));
}

pub fn save(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(194), (620, 400), WINDOW);
    saves(&mut l, cx, true);
    let w = cx.small.map_or(520, |s| s.0 - 20 - 66);
    let g = l.foot(20, 340, w + 60, 38);
    g.add(Item::new(rect(0, 8, w, 24), Kind::Edit { text: state.text.clone() }));
    let name = state.text.trim().to_string();
    let act = Act::All(vec![Act::Close, game(Action::Save(name.clone()))]);
    g.add(icon(rect(w + 8, 0, 50, 38), LightGreen, io::SAVE, cx.t(128), act).off_if(name.is_empty()));
    l
}

pub fn load(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(195), (620, 400), WINDOW);
    saves(&mut l, cx, false);
    let pick = state.pick.and_then(|i| cx.game.saves().into_iter().nth(i));
    let act = pick.as_ref().map_or(Act::Nothing, |s| {
        Act::All(vec![Act::Close, game(Action::Load(s.name.clone()))])
    });
    let b = icon(rect(0, 0, 50, 38), LightGreen, io::LOAD, cx.t(129), act).off_if(pick.is_none());
    l.foot(550, 340, 50, 38).add(b);
    l
}

pub fn end_game(cx: &Ctx) -> Layout {
    let mut l = Layout::new(cx.t(190), (240, 100), WINDOW);
    let g = l.group(16, 24, 209, 57);
    let quit = Act::All(vec![Act::Close, game(Action::Quit)]);
    g.add(icon(rect(0, 0, 71, 57), LightGreen, io::YES, cx.t(563), quit));
    g.add(icon(rect(72, 0, 71, 57), Red, io::NO, cx.t(562), Act::Close));
    g.add(icon(rect(144, 0, 65, 57), Grey, io::SAVE, cx.t(128), Act::Open(Window::Save)));
    l.modal = true;
    l
}

/// A window with a long text.
fn page(cx: &Ctx, title: &str, body: &str, background: Pic) -> Layout {
    page_of(cx, title, body, background, (280, 300))
}

fn page_of(cx: &Ctx, title: &str, body: &str, background: Pic, size: (i32, i32)) -> Layout {
    let (w, h) = match cx.small {
        Some(s) => (s.0 - 20, s.1 - 31),
        None => size,
    };
    let room = w - 8 - crate::item::SCROLL_BAR;
    let lines = cx.look.wrap(Font::Medium, body.trim_end(), room);
    let line = cx.look.height(Font::Medium) + 2;
    let h = h.min(lines.len() as i32 * line + 8).max(40);
    let mut l = Layout::new(title, (w + 20, h + 35), background);
    let kind = Kind::Page { lines, font: Font::Medium, ink: ink(YELLOW), even: None };
    l.group(10, 22, w, h).add(Item::new(rect(0, 0, w, h), kind));
    l
}

/// The keys, or what came with the player's own game.
fn long_text(cx: &Ctx, title: &str, body: &str) -> Layout {
    if cx.opt.scroll_bars || cx.is_small() {
        return page_of(cx, title, body, Pic::Io(1), (420, 365));
    }
    let mut l = Layout::new(title, (440, 400), Pic::Io(1));
    l.group(11, 21, 380, 32 * 11).add(even_text(body.trim_end(), 47, 32, 11));
    let g = l.group(396, 24, 30, 4 * 32);
    for (i, (pic, by)) in [(io::UP, -12), (io::UP, -2), (io::DOWN, 2), (io::DOWN, 12)].into_iter().enumerate() {
        g.add(icon(rect(0, 32 * i as i32, 30, 30), Green, pic, "", Act::Scroll(by)).face(Face::Plain));
    }
    l
}

/// A text with equally wide letters, `size` of them in a line.
fn even_text(body: &str, size: usize, count: i32, height: i32) -> Item {
    let lines = body.split('\n').flat_map(|line| even_lines(line, size)).collect();
    let kind = Kind::Page { lines, font: Font::Medium, ink: ink(YELLOW), even: Some(height) };
    Item::new(rect(0, 0, size as i32 * EVEN, count * height), kind)
}

/// A line of a text with equally wide letters, in parts of at most `room` letters.
fn even_lines(line: &str, room: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in line.split(' ') {
        let last = out.last_mut().expect("never empty");
        let used = last.chars().count();
        if used + 1 + word.chars().count() > room && !last.trim().is_empty() {
            out.push(word.to_string());
        } else {
            // (spaces at the beginning stay)
            if !(used == 0 && last.is_empty() && !line.starts_with(' ')) {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    out
}

pub fn keyboard(cx: &Ctx) -> Layout {
    long_text(cx, cx.t(182), cx.key_help)
}

pub fn read_me(cx: &Ctx) -> Layout {
    long_text(cx, cx.t(172), &cx.texts().read_me)
}

pub fn help_page(cx: &Ctx, topic: Topic) -> Layout {
    let (title, body) = match topic {
        Topic::Building(b) => (cx.texts().building(b), cx.texts().building_help(b)),
        Topic::Number(n) => (cx.t(183), cx.texts().help(n)),
        Topic::Economy => (cx.own(Word::Economy), Some(cx.own(Word::EconomyHelp))),
    };
    let mut l = page(cx, title, body.unwrap_or(cx.t(200)), Pic::Io(1));
    if let (Topic::Building(b), true) = (topic, cx.opt.chains) {
        let y = l.size.1 - 11;
        l.size.1 += 30;
        if let (Some(s), Some(g)) = (cx.small, l.groups.first_mut()) {
            // Room for the button.
            g.at.h = g.at.h.min(s.1 - 31 - 34);
            g.items[0].at.h = g.at.h;
        }
        let words_of = cx.own(Word::Chains);
        let w = (cx.look.width(Font::Medium, words_of) + 16).max(120);
        let act = game(Action::Chains(Some(b)));
        l.foot((l.size.0 - w) / 2, y, w, 26).add(words(rect(0, 0, w, 26), Grey, words_of, Font::Medium, act));
    }
    l
}

pub fn mission(cx: &Ctx) -> Layout {
    let Some(m) = cx.game.mission() else {
        return page(cx, cx.t(180), "", WINDOW);
    };
    let portrait = m.portrait.map(|p| (Pic::Io(p), cx.look.size(Pic::Io(p))));
    let hint = m.hint.as_deref().unwrap_or("");
    if !cx.is_small() && !(m.diary && cx.opt.scroll_bars) {
        let text = match (m.diary, cx.opt.scroll_bars) {
            (true, _) => hint.to_string(),
            // Many texts end with so many empty lines that the hint is out of sight. The original
            // only tells it behind the note in the post office.
            (false, false) => format!("{}\n\n\n\n{hint}", m.text),
            (false, true) => m.whole(),
        };
        return diary_page(cx, &text, portrait, &m);
    }
    let space = portrait.map_or(0, |p| p.1.w + 8);
    let mut l = page(cx, cx.t(180), &m.whole(), WINDOW);
    if cx.small.is_none() {
        // Large views show who speaks beside the text.
        l.size.0 += space;
        if let Some((p, s)) = portrait {
            l.decor(l.size.0 - 14 - s.w, 28, s.w, s.h).add(pic(rect(0, 0, s.w, s.h), p));
            l.size.1 = l.size.1.max(s.h + 50);
        }
    }
    let y = l.size.1 - 11;
    l.size.1 += 30;
    let mut x = (l.size.0 - 120) / 2;
    let mut w = 120;
    if m.gate {
        let room = cx.look.width(Font::Medium, cx.t(145)).max(cx.look.width(Font::Medium, cx.t(144)));
        w = ((l.size.0 - 44) / 2).min(room.max(104) + 6);
        x = l.size.0 / 2 - w - 2;
        l.foot(x + w + 4, y, w, 26).add(words(rect(0, 0, w, 26), Red, cx.t(145), Font::Medium, enter_gate()));
    }
    if let (Some(s), Some(g)) = (cx.small, l.groups.first_mut()) {
        // Room for the button.
        let h = g.at.h.min(s.1 - 31 - 34);
        g.at.h = h;
        g.items[0].at.h = h;
    }
    l.foot(x, y, w, 26).add(words(rect(0, 0, w, 26), Green, cx.t(144), Font::Medium, Act::Close));
    l
}

/// What the match asks, and the answers below it.
pub fn asked(cx: &Ctx) -> Layout {
    let Some(a) = cx.game.asked() else { return Layout::new("", (220, 60), WINDOW) };
    let small = cx.is_small();
    let w = cx.small.map_or(300, |s| (s.0 - 20).min(460));
    let step = if small { SMALL_BUTTON + 2 } else { 26 };
    let lines = cx.look.wrap(Font::Medium, a.text.trim_end(), w - 8 - crate::item::SCROLL_BAR);
    let high = lines.len() as i32 * (cx.look.height(Font::Medium) + 2) + 8;
    // (beside each other only where there is no room for all of them below each other)
    let answers = a.answers.len() as i32;
    let columns = if cx.small.is_some_and(|s| high.min(60) + answers * step > s.1 - 31 - 8) { 2 } else { 1 };
    let buttons = (answers + columns - 1) / columns * step;
    let room = cx.small.map_or(240, |s| s.1 - 31 - 8 - buttons);
    let h = high.min(room).max(40);
    let time = a.left.map(clock).unwrap_or_default();
    let who = cx.look.shorten(Font::Medium, &a.who, w - 60 - cx.look.width(Font::Medium, &time));
    let mut l = Layout::new(format!("{who}  {time}").trim(), (w + 20, 22 + h + 8 + buttons + 9), WINDOW);
    let kind = Kind::Page { lines, font: Font::Medium, ink: ink(YELLOW), even: None };
    l.group(10, 22, w, h).add(Item::new(rect(0, 0, w, h), kind));
    let g = l.foot(10, 22 + h + 8, w, buttons - 2);
    let wide = (w + 2) / columns;
    for (n, label) in (0..).zip(&a.answers) {
        let at = rect(n % columns * wide, n / columns * step, wide - 2, step - 2);
        let act = game(Action::Answer { question: a.id, choice: n as u8 });
        let shown = cx.look.shorten(Font::Medium, label, at.w - 8);
        g.add(words(at, Grey, &shown, Font::Medium, act).tip(label.as_str()));
    }
    l
}

fn enter_gate() -> Act {
    Act::All(vec![Act::Close, game(Action::EnterGate)])
}

/// A page as in the original: large for news, for which the match waits.
fn diary_page(cx: &Ctx, text: &str, portrait: Option<(Pic, PicSize)>, m: &Mission) -> Layout {
    let (w, h) = if m.diary { (500, 300) } else { (600, 440) };
    let mut l = Layout::new(cx.t(180), (w, h), Pic::Io(5));
    l.modal = !m.diary;
    l.group(20, 30, 52 * EVEN, h - 80).add(even_text(text, 52, (h - 80) / 14, 14));
    if let Some((p, s)) = portrait {
        l.decor(w - 30 - s.w, h - 32 - s.h, s.w, s.h).add(pic(rect(0, 0, s.w, s.h), p));
    }
    let mut button = |x: i32, color, text: &str, act| {
        // (the French gate is a little wider than the original's button)
        let w = (cx.look.width(Font::Medium, text) + 6).max(100);
        l.foot(x - w / 2, h - 50, w, 20).add(words(rect(0, 0, w, 20), color, text, Font::Medium, act));
    };
    if m.gate {
        button(w / 3, Grey, cx.t(144), Act::Close);
        button(2 * w / 3, Red, cx.t(145), enter_gate());
    } else {
        button(w / 2, Grey, cx.t(144), Act::Close);
    }
    l
}

pub fn music(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.t(188), (280, 280), WINDOW);
    let (tracks, playing) = cx.game.tracks();
    let w = cx.small.map_or(240, |s| (s.0 - 20).min(340));
    let h = cx.small.map_or(190, |s| s.1 - 31 - 42);
    let rows = tracks
        .iter()
        .enumerate()
        .map(|(i, t)| vec![if playing == Some(i) { ">" } else { "" }.to_string(), t.clone()])
        .collect();
    let list = Kind::List { head: Vec::new(), widths: vec![14], rows };
    l.group(20, 30, w, h).add(Item::new(rect(0, 0, w, h), list));
    let pick = state.pick.or(playing).unwrap_or(0);
    let count = tracks.len();
    let play = |n: usize| Act::All(vec![Act::Pick(n), game(Action::PlayTrack(n))]);
    let empty = count == 0;
    let g = l.foot(20, 230, 160, 34);
    let previous = play(if pick == 0 { count.saturating_sub(1) } else { pick - 1 });
    g.add(icon(rect(0, 0, 38, 34), Grey, io::PREVIOUS, cx.t(457), previous).tip("").off_if(empty));
    g.add(icon(rect(40, 0, 38, 34), Grey, io::MUSIC_ON, cx.t(225), play(pick)).off_if(empty));
    g.add(icon(rect(80, 0, 38, 34), Grey, io::MUSIC_OFF, cx.t(314), game(Action::StopTrack)).off_if(empty));
    let next = play((pick + 1) % count.max(1));
    g.add(icon(rect(120, 0, 38, 34), Grey, io::NEXT, "", next).off_if(empty));
    l
}

/// The letters on the screen, also in the first game's window.
pub const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm_.'"];

/// Letters for a controller or a finger: what is typed goes into the field of the
/// window below.
pub fn letters(cx: &Ctx, state: &State) -> Layout {
    let mut l = Layout::new(cx.own(Word::Name), (340, 210), WINDOW);
    l.modal = true;
    l.group(20, 26, 300, 24).add(Item::new(rect(0, 0, 300, 24), Kind::Edit { text: state.text.clone() }));
    let g = l.group(20, 56, 300, 112);
    for (y, row) in ROWS.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let c = if state.flag(0) { c.to_ascii_uppercase() } else { c };
            let at = rect(30 * x as i32, 28 * y as i32, 29, 27);
            g.add(words(at, Grey, &c.to_string(), Font::Large, Act::Letter(c)));
        }
    }
    let g = l.foot(20, 172, 300, 27);
    g.add(words(rect(0, 0, 45, 27), Grey, "A/a", Font::Medium, Act::Flip(0)).on_if(state.flag(0)));
    g.add(words(rect(46, 0, 98, 27), Grey, cx.own(Word::Space), Font::Medium, Act::Letter(' ')));
    g.add(words(rect(145, 0, 77, 27), Red, cx.own(Word::Erase), Font::Medium, Act::Erase));
    g.add(words(rect(223, 0, 77, 27), Green, cx.own(Word::Done), Font::Medium, Act::Done));
    l
}

pub fn diplomacy(cx: &Ctx, state: &State) -> Layout {
    let players = cx.game.players();
    let me = cx.game.me();
    // Seven beside oneself have room; more take turns.
    const ROWS: usize = 7;
    let others = players.len().max(2) - 1;
    let pages = others.div_ceil(ROWS);
    let page = state.page.min(pages - 1);
    let foot = if pages > 1 { 32 } else { 0 };
    let mut l = Layout::new(cx.own(Word::Diplomacy), (460, 60 + 46 * others.min(ROWS) as i32 + foot), WINDOW);
    let treaty = |p: &Player, i: usize, alliance: bool| {
        let (t, pic, word) = if alliance { (p.alliance, 61, Word::Alliance) } else { (p.peace, 100, Word::Peace) };
        let color = match t {
            Treaty::None => Grey,
            Treaty::Offered => LightGreen,
            Treaty::Valid(_) => Green,
        };
        let act = game(Action::Treaty { player: i, alliance, accept: t == Treaty::Offered });
        let left = match t {
            Treaty::Valid(Some(s)) => clock(s),
            _ => String::new(),
        };
        (button(rect(0, 0, 40, 40), color, Show::Pic(Pic::Io(pic)), cx.own(word), act), left)
    };
    let mut y = 26;
    for (i, p) in players.iter().enumerate().filter(|(i, _)| *i != me).skip(page * ROWS).take(ROWS) {
        let g = l.group(16, y, 428, 40);
        let face = Pic::io(io::PORTRAITS + p.portrait as usize % 13);
        g.add(pic(rect(0, 0, 34, 40), face));
        g.add(text(rect(42, 4, 132, 14), p.name.clone(), Font::Medium).ink(ink(p.color)));
        let nation = cx.texts().name(160 + p.nation as usize);
        g.add(text(rect(42, 22, 150, 13), nation, Font::Medium));
        if let Some(ping) = p.ping {
            g.add(text(rect(176, 4, 56, 14), format!("{ping} ms"), cx.fine()).right());
        }
        for (x, alliance) in [(240, true), (336, false)] {
            let (b, left) = treaty(p, i, alliance);
            g.add(Item { at: b.at.moved(x, 0), ..b });
            g.add(text(rect(x + 43, 0, 48, 40), left, Font::Small).ink(ink(GREEN)));
        }
        y += 46;
    }
    if pages > 1 {
        super::post::turn_page(&mut l, cx, (16, 26 + 46 * ROWS as i32, 30), page, pages, None);
        l.foot(142, 26 + 46 * ROWS as i32, 108, 26).add(text(rect(0, 7, 108, 14), format!("{} / {pages}", page + 1), Font::Medium));
    }
    l
}
