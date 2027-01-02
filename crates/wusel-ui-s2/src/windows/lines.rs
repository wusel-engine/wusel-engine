// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows that only the match knows, made of The Settlers II's parts: see [`Page`].

use crate::{
    game::{Action, Extra, House, Line, Page, Tone},
    geom::rect,
    item::{Act, Item, Kind, Show, State, button, icon, pic, text},
    layout::{LEFT, Layout, RIGHT, SMALL_BUTTON, WINDOW},
    look::{Font, Pic},
    paint::{GREEN, ORANGE, RED, YELLOW, ink},
    window::{Ctx, Topic, game, help},
};
use wusel_formats_s2::content::{
    io::{self, ButtonColor::{self, Green, Grey, LightGreen, Red}},
    map,
};

const WIDTH: i32 = 300;
/// Lines on a page of a large view.
const ROWS: usize = 11;
const NUMBER: i32 = 44;

pub fn window(cx: &Ctx, page: Extra, state: &State) -> Layout {
    let mut l = page_of(cx, cx.game.extra(page).unwrap_or_default(), state);
    l.modal = page.is_question();
    l
}

/// The next page in the window of a building; `next`: the one after it.
pub fn house(cx: &Ctx, h: &House, page: Page, next: usize, state: &State) -> Layout {
    let mut l = page_of(cx, page, state);
    let y = l.size.1 - 46;
    l.foot(13, y, 30, 32).add(help(cx, 0, 0, 30, 32, Topic::Building(h.kind)));
    l.foot(47, y, 64, 32).add(icon(rect(0, 0, 64, 32), Grey, io::NEXT_PAGE, cx.t(502), Act::Tab(next)));
    let go = game(Action::GoTo(h.at));
    l.foot(115, y, 30, 32).add(icon(rect(0, 0, 30, 32), Grey, io::GO_TO_PLACE, cx.t(460), go));
    l
}

/// A line that is nothing but words.
fn is_text(line: &Line) -> bool {
    line.name.is_empty() && line.pic.is_none() && line.count.is_none() && line.presses.is_empty() && line.write.is_none()
}

fn page_of(cx: &Ctx, mut page: Page, state: &State) -> Layout {
    let (w, step) = cx.small.map_or((WIDTH, 30), |s| (WIDTH.min(s.0 - LEFT - RIGHT), SMALL_BUTTON + 2));
    // Words of any length go on in the next line.
    let all = std::mem::take(&mut page.lines).into_iter().flat_map(|line| {
        if !is_text(&line) {
            return vec![line];
        }
        cx.look.wrap(Font::Medium, &line.words, w).into_iter().map(|words| Line { words, tone: line.tone, ..Line::default() }).collect()
    });
    page.lines = all.collect();
    // A small view folds them itself.
    let each = if cx.is_small() { usize::MAX } else { ROWS };
    let pages = page.lines.len().div_ceil(each).max(1);
    let rows = page.lines.len().clamp(1, ROWS) as i32;
    let mut l = Layout::new(page.title, (w + 26, 24 + rows * step + 52), WINDOW);
    let now = state.page.min(pages - 1);
    for (i, one) in page.lines.iter().skip(now.saturating_mul(each)).take(each).enumerate() {
        line(&mut l, cx, one, 24 + i as i32 * step, w, &state.text);
    }
    if pages > 1 {
        let y = l.size.1 - 46;
        let previous = icon(rect(0, 0, 32, 32), Grey, io::PREVIOUS, cx.own(crate::words::Word::Previous), Act::Page(now.saturating_sub(1)));
        let next = icon(rect(34, 0, 32, 32), Grey, io::NEXT, cx.own(crate::words::Word::NextStep), Act::Page(now + 1));
        let turn = l.foot(13 + w - 66, y, 66, 32);
        turn.add(previous.off_if(now == 0)).add(next.off_if(now + 1 == pages));
    }
    l
}

/// `written`: in the field, if the line has one.
fn line(l: &mut Layout, cx: &Ctx, line: &Line, y: i32, w: i32, written: &str) {
    let b = if cx.is_small() { SMALL_BUTTON } else { 28 };
    let color = match line.tone {
        Tone::Usual => YELLOW,
        Tone::Good => GREEN,
        Tone::Middle => ORANGE,
        Tone::Bad => RED,
    };
    let g = l.group(13, y, w, b);
    if let Some(order) = line.write {
        let name = written.trim().to_string();
        g.add(Item::new(rect(0, (b - 24) / 2, w - b - 6, 24), Kind::Edit { text: written.to_string() }));
        let nothing = name.is_empty();
        let act = Act::All(vec![Act::Close, game(Action::Named(order, name))]);
        g.add(icon(rect(w - b, 0, b, b), LightGreen, io::YES, &line.name, act).off_if(nothing));
        return;
    }
    if line.pic.is_none() && line.count.is_none() && line.presses.is_empty() && line.words.is_empty() {
        let name = cx.look.shorten(Font::Medium, &line.name, w);
        let cut = name != line.name;
        let head = text(rect(0, 0, w, b), name, Font::Medium).center().ink(ink(color));
        g.add(if cut { head.tip(line.name.as_str()) } else { head });
        return;
    }
    let mut left = 0;
    if let Some(shown) = line.pic {
        let at = rect(0, (b - 26) / 2, 26, 26);
        g.add(pic(at, Pic::Map(map::ICON_BACKGROUND as u16)));
        g.add(pic(at, shown).tip(line.name.as_str()));
        left = 32;
    }
    // At the right edge. (The first one comes first for the keys, too.)
    let mut right = w - line.presses.len() as i32 * (b + 2);
    for (i, press) in line.presses.iter().enumerate() {
        let at = rect(right + 2 + i as i32 * (b + 2), 0, b, b);
        let color = if press.on { Green } else { Grey };
        let off = press.act == Act::Nothing;
        g.add(button(at, color, Show::Pic(press.pic), &press.name, press.act.clone()).on_if(press.on).off_if(off));
    }
    if let Some((number, less, more)) = &line.count {
        right -= 2 * b + NUMBER + 4;
        let x = right + 4;
        let step = |x: i32, color: ButtonColor, n: usize, tip: &str, act: &Act| {
            icon(rect(x, 0, b, b), color, n, tip, act.clone()).off_if(*act == Act::Nothing)
        };
        g.add(step(x, Red, io::LESS, cx.t(500), less));
        let number = cx.look.shorten(Font::Medium, number, NUMBER);
        g.add(text(rect(x + b, 0, NUMBER, b), number, Font::Medium).center());
        g.add(step(x + b + NUMBER, LightGreen, io::MORE, cx.t(501), more));
    }
    let room = (right - left).max(0);
    let mut write = |y: i32, h: i32, font: Font, words: &str, color| {
        let short = cx.look.shorten(font, words, room);
        let cut = short != words;
        let item: Item = text(rect(left, y, room, h), short, font).ink(ink(color));
        g.add(if cut { item.tip(words) } else { item });
    };
    match (line.name.is_empty(), line.words.is_empty()) {
        (false, false) => {
            write(0, b / 2, Font::Medium, &line.name, YELLOW);
            write(b / 2, b - b / 2, cx.fine(), &line.words, color);
        }
        (true, _) => write(0, b, Font::Medium, &line.words, color),
        _ => write(0, b, Font::Medium, &line.name, color),
    }
}
