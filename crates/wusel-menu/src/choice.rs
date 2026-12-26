// SPDX-License-Identifier: GPL-3.0-or-later

//! The page on which somebody chooses a game (kind `games`): the same whatever the menu looks like,
//! and with a theme and a ground of its own, for it belongs to none of the games. Each of them has a
//! sign; what else there is to say stands quietly below.

use crate::usual::{button, held};
use std::{borrow::Cow, sync::LazyLock};
use wusel_input::action::Action;
use wusel_ui::{
    draw::Pic,
    node::*,
    page::*,
    screen::Room,
    skin,
    theme::{Plate, Role, Theme},
};

/// The kind of the page.
pub const KIND: &str = "games";

const GAP: f32 = 18.0;

pub fn theme() -> &'static Theme {
    static THEME: LazyLock<Theme> = LazyLock::new(|| {
        let mut t = Theme::default();
        // our own file belongs to the program: a mistake shows in the tests
        if let Err(e) = t.read(include_str!("choice.theme")) {
            log::error!("the theme of the page with the games, {e}");
        }
        t
    });
    &THEME
}

/// Its letters.
pub fn fonts() -> [(String, Cow<'static, [u8]>); 2] {
    [
        ("choice-names".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/Alegreya-ExtraBold.ttf"))),
        ("choice-text".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Medium.ttf"))),
    ]
}

/// What lies behind the page: a still picture that is already dark enough to write on, and at first
/// a tiny one like it. Another picture only has to take the place of `signs/land.webp` (and be made
/// small for `land.tiny.webp`): it covers the window whatever shape that has, so what counts belongs
/// in its middle.
const LAND: &str = "choice.land";
/// The same without a picture: from one dark colour to another.
const DARK: &str = "choice.dark";

pub fn files() -> [(String, Cow<'static, [u8]>); 3] {
    [
        (LAND.into(), Cow::Borrowed(include_bytes!("../signs/land.webp"))),
        (format!("{LAND}.tiny"), Cow::Borrowed(include_bytes!("../signs/land.tiny.webp"))),
        (DARK.into(), Cow::Borrowed(include_bytes!("../signs/dark.webp"))),
    ]
}

/// The picture belongs to the page ([`Page::about`]); one without it has the plain ground.
pub fn on_land(mut page: Page) -> Page {
    page.about = Some(About { pic: Some(LAND.into()), ..About::default() });
    page
}

pub fn ground(page: &Page) -> &'static str {
    let land = Pic::from(LAND);
    if page.about.as_ref().is_some_and(|a| a.pic == Some(land)) { LAND } else { DARK }
}

/// Our own sign for a game (`s2`), a WebP file: a number, and beside it something the game is known for.
pub fn drawing(game: &str) -> Option<&'static [u8]> {
    Some(match game {
        "s1" => include_bytes!("../signs/s1.webp"),
        "s2" => include_bytes!("../signs/s2.webp"),
        "s3" => include_bytes!("../signs/s3.webp"),
        "s4" => include_bytes!("../signs/s4.webp"),
        "wl" => include_bytes!("../signs/wl.webp"),
        _ => return None,
    })
}

/// The pixels of [`sign`]: width, height, straight sRGB with alpha. `here`: the game is installed;
/// the sign of another one is grey and faint.
pub fn drawn_sign(game: &str, here: bool) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h, mut rgba) = wusel_ui::files::decode(drawing(game)?).inspect_err(|e| log::error!("the sign of {game}: {e}")).ok()?;
    if !here {
        for p in rgba.chunks_exact_mut(4) {
            let grey = (u32::from(p[0]) * 3 + u32::from(p[1]) * 6 + u32::from(p[2])) / 10;
            for c in &mut p[..3] {
                *c = ((u32::from(*c) + 2 * grey) / 3) as u8;
            }
            p[3] = (u32::from(p[3]) * 55 / 100) as u8;
        }
    }
    Some((w, h, rgba))
}

/// How high a line of these letters is.
fn line(r: Role) -> f32 {
    let t = &theme().texts[r as usize];
    (t.size * t.line).ceil()
}

/// One game: its name as it writes it itself, or in our letters if it is not here.
fn game(i: &Item, chosen: bool, high: f32, notes: u16) -> Node {
    let mut kids = match i.pic {
        Some(p) => {
            let mut n = picture(p, 100.0, high).wide();
            if let Kind::Picture { fit, .. } = &mut n.kind {
                *fit = Fit::Whole;
            }
            vec![n, label(&i.name).lines(1).centered().wide()]
        }
        None => {
            let name = label(&i.name).role(Role::Head).tone(Tone::Note).lines(2).centered();
            let high = high + line(Role::Label) + 8.0;
            vec![column(vec![name]).align(Align::Stretch, Align::Center).height(Len::Units(high)).wide()]
        }
    };
    if notes > 0 && !i.note.is_empty() {
        kids.push(note(&i.note).lines(notes).centered().wide());
    }
    let help = if i.help.is_empty() { &i.note } else { &i.help };
    held(i, press(i.id, column(kids).gap(8.0))).plate(Plate::Card).chosen(chosen).help(help)
}

/// Whose interface: side by side, the chosen one with a check.
fn whose(l: &Items, beside: bool, low: bool) -> Node {
    let of = |(n, i): (usize, &Item)| {
        let on = l.chosen == Some(n);
        let mut words = vec![label(&i.name).lines(1)];
        if !low {
            words.push(note(&i.note).lines(2));
        }
        let check = if on { sign(Sign::Check, 32.0).tone(Tone::Accent) } else { space().width(Len::Units(32.0)).height(Len::Units(32.0)) };
        let help = if i.help.is_empty() { &i.note } else { &i.help };
        held(i, press(i.id, row(vec![check.own(Align::Center), column(words).gap(0.0).wide()]))).plate(Plate::Button).chosen(on).help(help).wide()
    };
    let all = l.items.iter().enumerate().map(of).collect();
    if beside { row(all).gap(GAP) } else { column(all).gap(10.0) }.id(l.id).most(1560.0, 0.0).wide().own(Align::Center)
}

pub fn arrange(page: &Page, room: &Room) -> Node {
    let low = room.h < 780.0;
    // held upright, or a window that is narrow
    let slim = room.w < 1000.0;
    let (edge, gap) = if low { (16.0, 10.0) } else { (36.0, 20.0) };

    // the title in the middle, whatever stands beside it
    let side = 64f32.max(room.finger);
    let back = match &page.back {
        Some(word) => icon_button(BACK, Sign::Left, word).key(Action::Back).hint_over(),
        None => space(),
    };
    let mut words = vec![title(&page.title).lines(1).centered().wide()];
    let says = !page.note.is_empty() && room.h >= 560.0;
    if says {
        words.push(note(&page.note).lines(if slim { 2 } else { 1 }).centered().wide());
    }
    let words = column(words).gap(0.0).wide();
    let top = row(vec![back.width(Len::Units(side)).own(Align::Center), words, space().width(Len::Units(side))]).gap(8.0);

    // below the games: whose interface, whether the others may come in, and what is seldom needed
    let mut foot: Vec<Node> = Vec::new();
    let mut taken = 0.0;
    let line_high = side.max(theme().target) + gap;
    if let Some(Body::Items(l)) = page.part("manner") {
        let beside = !slim;
        foot.push(whose(l, beside, low));
        taken += if beside { 1.0 } else { l.items.len() as f32 } * (line_high + if low { 0.0 } else { 2.0 * line(Role::Note) });
    }
    if let Some(Body::Options(o)) = page.part("guests") {
        taken += o.len() as f32 * line_high;
        foot.push(column(o.iter().map(skin::entry).collect()).gap(6.0).most(1240.0, 0.0).wide().own(Align::Center));
    }
    if let Some(Body::Items(l)) = page.part("more") {
        taken += line_high;
        foot.push(row(l.items.iter().map(|i| button(i, true)).collect()).gap(GAP).own(Align::Center));
    }
    if let Some(h) = skin::hints(page).filter(|_| room.h >= 860.0) {
        taken += 56.0;
        foot.push(h);
    }

    let mut kids = vec![top];
    if let Some(Body::Items(l)) = page.part("main") {
        let pad = theme().look(Plate::Card);
        let columns = if slim { 2.min(l.items.len()) } else { l.items.len() }.max(1);
        let lines = l.items.len().div_ceil(columns) as f32;
        let wide = (room.w - 2.0 * edge).min(theme().page_width);
        let each = (wide + GAP) / columns as f32 - GAP - 2.0 * pad.pad_x;
        // (more lines where they are short)
        let notes: u16 = if low { 0 } else { 2 + u16::from(each < 260.0) };
        // what the page has left for the names of the games
        let around = 2.0 * pad.pad_y + 16.0 + line(Role::Label) + f32::from(notes) * line(Role::Note);
        let head = line(Role::Title) + if says { line(Role::Note) * if slim { 2.0 } else { 1.0 } } else { 0.0 };
        let left = room.h - 1.2 * edge - head - taken - 2.0 * gap;
        let high = (each * 0.68).min((left + GAP) / lines - GAP - around).max(if low { 56.0 } else { 90.0 });
        let needed = lines * (high + around + GAP) - GAP;
        let all: Vec<Node> = l.items.iter().enumerate().map(|(n, i)| game(i, l.chosen == Some(n), high, notes)).collect();
        let all = grid(100.0, columns, all).gap(GAP).id(l.id);
        let all = if needed > left + 1.0 { scroll(page.id.at(1), all) } else { all };
        kids.push(column(vec![all.wide()]).align(Align::Stretch, Align::Center).fill());
    }
    kids.push(column(foot).gap(gap));
    column(vec![column(kids).gap(gap).fill().most(theme().page_width, 0.0)]).align(Align::Center, Align::Start).pad(edge, edge * 0.6).fill()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_theme_can_be_read() {
        Theme::default().read(include_str!("choice.theme")).unwrap();
    }

    /// Of the ground the letters are light on: the brightest part of it is still dark.
    #[test]
    fn one_can_write_on_the_ground() {
        let all = files();
        assert_eq!([&*all[0].0, &*all[1].0, &*all[2].0], ["choice.land", "choice.land.tiny", "choice.dark"]);
        for (name, file) in &all {
            let (w, h, rgba) = wusel_ui::files::decode(file).unwrap();
            let bright = |c: u32| {
                let of = |x: u32, y: u32| rgba[((y * w + x) * 4) as usize..][..3].iter().map(|v| u64::from(*v)).sum::<u64>() / 3;
                (0..h / 6).map(|y| of(c, y)).sum::<u64>() / u64::from((h / 6).max(1))
            };
            let most = (0..w).map(bright).max().unwrap();
            assert!(most < 130, "{name}: {most}");
        }
        assert_eq!((ground(&Page::new("games", KIND, "")), ground(&on_land(Page::new("games", KIND, "")))), (DARK, LAND));
    }

    #[test]
    fn every_game_has_a_sign_and_all_are_alike() {
        let sizes: Vec<_> = ["s1", "s2", "s3", "s4", "wl"].map(|g| wusel_ui::files::size(drawing(g).unwrap()).unwrap()).into();
        assert!(sizes.iter().all(|s| *s == sizes[0] && s.0 >= 800), "{sizes:?}");
        let (there, not) = (drawn_sign("s2", true).unwrap(), drawn_sign("s2", false).unwrap());
        let sum = |p: &[u8]| p.iter().skip(3).step_by(4).map(|a| u64::from(*a)).sum::<u64>();
        assert!(sum(&not.2) < sum(&there.2));
        assert!(drawing("s9").is_none());
    }
}
