// SPDX-License-Identifier: GPL-3.0-or-later

//! The window of a lesson: its tasks, which are ticked off one after the other, what the one of now is
//! about, and buttons with words for what one can do there. It only shows what the client says.

use crate::{
    game::Action,
    geom::rect,
    item::{Act, Item, Kind, SCROLL_BAR, text, words},
    layout::{Layout, SMALL_BUTTON, WINDOW},
    look::Font,
    paint::{GREEN, GREY, WHITE, YELLOW, ink},
    window::{Ctx, game},
};
use wusel_formats_s2::content::io::ButtonColor;

const FONT: Font = Font::Medium;
/// How wide it is beside the land.
const WIDE: i32 = 270;
/// The box in front of a task, and where its words begin.
const MARK: i32 = 9;
const WORDS: i32 = 16;

pub fn lesson(cx: &Ctx) -> Layout {
    let Some(it) = cx.game.lesson() else { return Layout::new("", (220, 60), WINDOW) };
    let small = cx.is_small();
    let w = cx.small.map_or(WIDE, |s| (s.0 - 20).min(460));
    let line = cx.look.height(FONT) + 2;

    // (a small view has room for the task of now only)
    let all = it.tasks.iter().enumerate().filter(|(n, _)| !small || *n == it.done);
    let mut tasks: Vec<Item> = Vec::new();
    let mut y = 0;
    for (n, task) in all {
        let (color, box_color) = match n.cmp(&it.done) {
            std::cmp::Ordering::Less => (GREEN, ButtonColor::Green),
            std::cmp::Ordering::Equal => (YELLOW, ButtonColor::Grey),
            std::cmp::Ordering::Greater => (GREY, ButtonColor::Grey),
        };
        tasks.push(Item::new(rect(0, y + (line - MARK) / 2, MARK, MARK), Kind::Field { color: box_color, raised: n < it.done }));
        for part in cx.look.wrap(FONT, task, w - WORDS) {
            tasks.push(text(rect(WORDS, y, w - WORDS, line), part, FONT).ink(ink(color)));
            y += line;
        }
        y += 2;
    }

    let mut buttons: Vec<(&str, Act)> = Vec::new();
    if let Some(at) = it.at {
        let go = game(Action::GoTo(at));
        // (the window lies over the place there)
        buttons.push((it.show.as_str(), if small { Act::All(vec![Act::Close, go]) } else { go }));
    }
    buttons.extend(it.ways.iter().enumerate().map(|(n, way)| (way.as_str(), game(Action::Lesson(n)))));
    let many = buttons.len() as i32;
    let (columns, step) = if small { (many.max(1), SMALL_BUTTON + 2) } else { (1, 26) };
    let high = (many + columns - 1) / columns * step;

    let lines = cx.look.wrap(FONT, it.text.trim_end(), w - 8 - SCROLL_BAR);
    let needs = lines.len() as i32 * line + 8;
    let room = cx.small.map_or(180, |s| s.1 - 31 - 20 - high - y);
    let h = needs.min(room).max(40);

    let count = if small && it.done < it.tasks.len() { format!(" ({}/{})", it.done + 1, it.tasks.len()) } else { String::new() };
    let title = cx.look.shorten(FONT, &it.title, w - 50 - cx.look.width(FONT, &count));
    let below = 24 + y + if y > 0 { 4 } else { 0 };
    let mut l = Layout::new(format!("{title}{count}"), (w + 20, below + h + 8 + high + 9), WINDOW);
    if !tasks.is_empty() {
        l.group(10, 24, w, y).items = tasks;
    }
    let page = Kind::Page { lines, font: FONT, ink: ink(WHITE), even: None };
    let g = l.group(10, below, w, h);
    g.under = true;
    g.add(Item::new(rect(0, 0, w, h), page));
    if many > 0 {
        let wide = (w + 2) / columns;
        let g = l.foot(10, below + h + 8, w, high - 2);
        for (n, (label, act)) in (0..).zip(buttons) {
            let at = rect(n % columns * wide, n / columns * step, wide - 2, step - 2);
            let color = if it.ways.is_empty() || n > 0 { ButtonColor::Grey } else { ButtonColor::Green };
            g.add(words(at, color, &cx.look.shorten(FONT, label, at.w - 8), FONT, act).tip(label));
        }
    }
    l
}
