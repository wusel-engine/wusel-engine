//! The table after the match. The original draws it into a picture of 800 x
//! 600 pixels, which fills the screen; views too small for that get the same
//! table in a window.

use super::Ctx;
use crate::{
    game::{Action, End, Outcome},
    geom::{Rect, rect},
    item::{Act, Item, Kind, Table, button, text, title, words},
    layout::{Placed, SMALL, Sheet},
    look::{Look, Pic},
    words::Word,
};
use wusel_formats_s3::contents::PictureRef;

/// The picture in file 2.
pub const TABLE: u16 = 15;
/// Its size, and in it: place of the headline, the table and its columns.
const WHOLE: (i32, i32) = (800, 600);
const HEADLINE: Rect = rect(282, 27, 236, 26);
const PLACE: Rect = rect(15, 78, 768, 502);
const COLUMNS: [i32; 10] = [186, 268, 332, 397, 460, 524, 589, 652, 716, 783];

fn outcome(look: &Look, end: &End) -> String {
    match end.outcome {
        Outcome::Won => look.texts.menu(207),
        Outcome::Lost => look.texts.menu(208),
        Outcome::Draw => look.texts.game(348),
    }
    .to_string()
}

/// Player, score and so on, for the columns `from..to` of the nine.
/// The colours of the players are at least as light as `light`.
fn table(look: &Look, end: &End, (from, to): (usize, usize), light: f32) -> Table {
    let numbers = (from..to).map(|n| 195 + n as u16);
    let rows = end.rows.iter().map(|r| {
        let values = r.values[from..to].iter().map(u32::to_string);
        (super::system::lighter(r.color, light), [r.name.clone()].into_iter().chain(values).collect())
    });
    Table {
        head: [193].into_iter().chain(numbers).map(|n| look.texts.menu(n).to_string()).collect(),
        rows: rows.collect(),
        ..Table::default()
    }
}

/// The lines the picture has room for.
const LINES: usize = 20;

/// On the whole screen, from the player `first` on; `None` if the view is too small for the picture.
pub fn placed(look: &Look, end: &End, view: (i32, i32), first: usize) -> Option<Placed> {
    if view.0 < WHOLE.0 || view.1 < WHOLE.1 {
        return None;
    }
    let area = rect((view.0 - WHOLE.0) / 2, (view.1 - WHOLE.1) / 2, WHOLE.0, WHOLE.1);
    let at = |r: Rect| r.moved(area.x, area.y);
    let (page, pages) = (first.min(end.rows.len().saturating_sub(1)) / LINES, end.rows.len().div_ceil(LINES));
    let part = End { outcome: end.outcome, rows: end.rows.iter().skip(page * LINES).take(LINES).cloned().collect() };
    // (the stone is lighter than the cloth of the windows)
    let mut t = table(look, &part, (0, 9), 0.4);
    t.columns = COLUMNS.iter().map(|x| x - PLACE.x).collect();
    t.head_height = 20;
    t.row_height = 24;
    let mut items = vec![
        Item::new(area, Kind::Pic { pic: Pic::File(PictureRef::gui(2, TABLE)) }),
        title(at(HEADLINE), look.texts.menu(240)),
        title(at(rect(100, 27, 178, 26)), outcome(look, end)),
        Item::new(at(PLACE), Kind::Table(Box::new(t))),
    ];
    if pages > 1 {
        for (x, pic, to, tip) in [(18, 225, page.checked_sub(1), 77), (74, 228, Some(page + 1).filter(|p| *p < pages), 78)] {
            let act = Act::First(to.unwrap_or(page) * LINES);
            items.push(button(at(rect(x, 28, 24, 24)), Pic::File(PictureRef::gui(3, pic)), look.texts.menu(tip), act).off_if(to.is_none()));
        }
        items.push(text(at(rect(42, 30, 32, 20)), format!("{}/{pages}", page + 1)));
    }
    items.push(words(at(rect(530, 24, 124, 32)), Word::KeepWatching.get(look.language), Act::Game(Action::KeepWatching)));
    items.push(words(at(rect(660, 24, 124, 32)), look.texts.game(260), Act::Game(Action::Quit)));
    Some(Placed { area, items, fold: 0, folds: 1 })
}

/// The same for a window: two halves of the columns.
pub fn sheet(cx: &Ctx) -> Sheet {
    let Some(end) = cx.game.end() else { return Sheet::new("") };
    let mut s = Sheet::new(outcome(cx.look, &end));
    let wide = 360;
    // In a window every player gets a line; many go to the next page.
    let rows = 5;
    let blocks: Vec<_> = end.rows.chunks(rows).map(<[_]>::to_vec).collect();
    for (from, to) in [(0, 5), (5, 9)] {
        for block in &blocks {
            let part = End { outcome: end.outcome, rows: block.clone() };
            let mut t = table(cx.look, &part, (from, to), 0.22);
            let (first, each) = (SMALL.px(105), SMALL.px(51));
            t.columns = (0..=(to - from) as i32).map(|n| first + each * n).collect();
            t.head_height = SMALL.px(20);
            t.row_height = SMALL.px(20);
            let high = 26 + 20 * rows as i32;
            s.group(0, 0, wide, high).add(Item::new(rect(0, 0, wide, high), Kind::Table(Box::new(t))));
        }
    }
    let g = s.group(0, 0, wide, 34);
    g.add(words(rect(30, 0, 144, 32), cx.word(Word::KeepWatching), Act::Game(Action::KeepWatching)));
    g.add(words(rect(186, 0, 144, 32), cx.t(260), Act::Game(Action::Quit)));
    s
}
