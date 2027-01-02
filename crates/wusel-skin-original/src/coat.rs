// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own menus for the games: all of them work in the same way and have the same sizes, and look alike
//! but for one colour, which only what counts has: the button a page is about, what is chosen, and the
//! signs of the start page. Everything else is dark and calm. Nothing in them is cut out of a game's files
//! but its name, which stands above the entries of the start page.

use crate::{
    Keep,
    calm::{Calm, DUSK},
    stuff::{self, Hue, Made, Stuff, mix},
};
use std::{borrow::Cow, fmt::Write, path::Path};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_menu::usual::{begin, front};
use wusel_ui::{
    node::{Node, id},
    page::Page,
    screen::Room,
    theme::{MEASURES, Theme},
};

/// So large is the ground of a page over a match before it begins again, in pixels.
const PAGE: (u32, u32) = (1344, 832);

/// The colour of a game, and the darker one it goes into.
fn colour(game: GameId) -> (u32, u32) {
    match game {
        GameId::S1 => (0x7a_4f_a3, 0x52_30_72),
        GameId::S2 => (0xbd_5c_1a, 0x8d_42_0e),
        GameId::S3 | GameId::Wl => (0x3f_68_b8, 0x23_44_87),
        GameId::S4 => (0x1f_7c_84, 0x12_53_5a),
    }
}

/// What all of it stands on, and the letters on it.
const PANEL: u32 = 0x0f_13_17;
const INK: u32 = 0xf4_f6_f8;
const NOTE: u32 = 0xc4_c9_cf;
/// Deeper than that: lists and fields.
const DEEP: u32 = 0x0a_0d_10;
/// The button of what deletes something, from its top to its bottom. Nothing else is red.
const WARN: (u32, u32) = (0xc6_3f_35, 0xa5_2c_24);

/// One colour over another, as the eye sees it. (The card mixes light: whatever lies on something known is made here.)
fn over(c: u32, much: f32, on: u32) -> u32 {
    let m = mix(hue(on), hue(c), much).map(|v| v.round() as u32);
    m[0] << 16 | m[1] << 8 | m[2]
}

/// White over something, so much of it.
fn light(much: f32, on: u32) -> u32 {
    over(0xff_ff_ff, much, on)
}

/// How much the card has to cover for the eye to see this much covered.
fn cover(much: f32) -> u8 {
    ((1.0 - (1.0 - much).powf(2.2)) * 255.0).round() as u8
}

/// What the pages over a match of this game stand on: from its dark to its light places.
fn board(game: GameId) -> (u32, u32) {
    match game {
        GameId::S1 => (0x20_0b_08, 0x36_15_10),
        GameId::S2 => (0x24_12_06, 0x3a_20_0c),
        GameId::S3 => (0x0a_13_2c, 0x15_24_4c),
        GameId::S4 => (0x08_20_0e, 0x13_38_1c),
        GameId::Wl => (0x1e_13_0d, 0x32_21_17),
    }
}

fn hue(c: u32) -> Hue {
    [16, 8, 0].map(|s| (c >> s & 255) as f32)
}

/// Its theme: the sizes, what all share, and its own colour.
pub fn theme(game: GameId) -> String {
    let (own, deep) = colour(game);
    let mut t = [MEASURES, include_str!("coat.theme")].concat();
    // (round corners, a thin line, no shadow)
    for name in ["button", "main", "tab", "key", "card", "row", "field"] {
        _ = writeln!(t, "{name}.radius = 11\n{name}.line = 1.3\n{name}.shadow = 0");
    }
    for name in ["panel", "sheet", "bar"] {
        _ = writeln!(t, "{name}.line = 1.3\n{name}.shadow = 0");
    }
    // (as good as opaque: the landscape behind it is only a guess)
    let mut plate = |name: &str, fill: u32, fill2: u32, much: f32, line: u32, note: u32| {
        let a = cover(much);
        _ = writeln!(t, "{name}.fill = {fill:06x}{a:02x}\n{name}.fill2 = {fill2:06x}{a:02x}\n{name}.line_color = {line:06x}\n{name}.ink = {INK:06x}\n{name}.note = {note:06x}");
    };
    let rim = light(0.14, PANEL);
    plate("panel", PANEL, PANEL, 0.935, rim, NOTE);
    plate("bar", PANEL, PANEL, 0.95, rim, NOTE);
    plate("sheet", 0x14_18_1d, 0x14_18_1d, 0.97, light(0.2, 0x14_18_1d), NOTE);
    plate("bubble", 0x1b_20_26, 0x1b_20_26, 0.98, light(0.2, 0x1b_20_26), NOTE);
    let button = light(0.11, PANEL);
    for name in ["button", "tab", "key"] {
        plate(name, button, button, 1.0, light(0.22, PANEL), INK);
    }
    plate("card", light(0.05, PANEL), light(0.05, PANEL), 1.0, rim, NOTE);
    let field = over(DEEP, 0.55, PANEL);
    plate("row", field, field, 1.0, light(0.08, PANEL), NOTE);
    plate("field", field, field, 1.0, light(0.2, PANEL), NOTE);
    let edge = light(0.35, own);
    plate("main", light(0.1, own), own, 1.0, edge, INK);
    for name in ["quiet", "strip", "page"] {
        _ = writeln!(t, "{name}.ink = {INK:06x}\n{name}.note = {NOTE:06x}");
    }
    _ = writeln!(t, "chosen.fill = {own:06x}\nchosen.ink = {INK:06x}\nchosen.note = {INK:06x}\nchosen.line_color = {edge:06x}");
    // (words in this colour are read on the dark panel)
    let bright = light(0.55, own);
    _ = writeln!(t, "accent = {bright:06x}\nring_color = {bright:06x}");
    let way = light(0.2, PANEL);
    _ = writeln!(t, "groove.fill = {way:06x}\nlevel.fill = {own:06x}\nknob.fill = {INK:06x}\nrail.fill = {:06x}\ngrip.fill = {:06x}", light(0.06, PANEL), light(0.35, PANEL));
    _ = writeln!(t, "look.thin-line.fill = {rim:06x}\nlook.chip.line_color = {:06x}", light(0.3, PANEL));
    // the button of what deletes something
    let (top, bottom) = WARN;
    _ = writeln!(t, "look.warn = main\nlook.warn.fill = {top:06x}\nlook.warn.fill2 = {bottom:06x}\nlook.warn.line_color = {:06x}", light(0.35, top));
    // a line of the settings, and the number in front of a player
    _ = writeln!(t, "look.line = row\nlook.number = row\nlook.number.fill = {:06x}\nlook.number.line = 0\nlook.number.pad_x = 0\nlook.number.pad_y = 0", light(0.12, PANEL));
    // what lies over the landscape on the start page: its buttons, those that are seldom needed, and the fields of their signs
    let much = cover(0.95);
    for (name, fill) in [("start", 0x14_19_1e), ("dark", 0x17_1c_21), ("small", 0x17_1c_21), ("switch", 0x17_1c_21)] {
        if name != "small" && name != "switch" {
            _ = writeln!(t, "look.{name} = button");
        }
        _ = writeln!(t, "look.{name}.fill = {fill:06x}{much:02x}\nlook.{name}.line_color = {:06x}", light(0.2, fill));
    }
    _ = writeln!(t, "look.mark = row\nlook.mark.fill = {own:06x}\nlook.mark.fill2 = {deep:06x}\nlook.mark.line = 0\nlook.mark.pad_x = 0\nlook.mark.pad_y = 0");
    _ = writeln!(t, "look.mark-quiet = row\nlook.mark-quiet.fill = {:06x}\nlook.mark-quiet.line = 0\nlook.mark-quiet.pad_x = 0\nlook.mark-quiet.pad_y = 0", light(0.12, 0x17_1c_21));
    _ = writeln!(t, "look.rule.fill = {:06x}", light(0.25, PANEL));
    for name in ["small", "version", "name", "dark", "start", "switch", "mark", "mark-quiet"] {
        _ = writeln!(t, "look.{name}.ink = {INK:06x}\nlook.{name}.note = {INK:06x}");
    }
    t
}

pub fn fonts() -> Vec<(String, Cow<'static, [u8]>)> {
    vec![
        ("coat-names".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-stone/assets/AlegreyaSC-ExtraBold.ttf"))),
        ("coat-text".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Medium.ttf"))),
        ("coat-strong".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Bold.ttf"))),
    ]
}

/// What a large page over a match stands on, with its frame: [`stuff::EDGE`] pixels at each side, each of them
/// [`stuff::SCALE`] units. Between them it goes on in itself.
pub fn ground(game: GameId) -> Image {
    let (low, high) = board(game);
    let seed = game as u32 * 100 + 7;
    // (boards make a pattern where they begin again: a page is of one piece)
    let stuff = Stuff::new(&Made::Wood(0), hue(low), hue(high), seed);
    stuff::framed(&stuff.calm(PAGE, Calm { endless: true, seen: 0.75, bright: 0.9 }, seed), DUSK)
}

/// `folder`: where the game is, for its name. `fine`: as [`crate::Original::fine`].
pub fn pictures(game: GameId, folder: &Path, language: &str, keep: Keep) -> Vec<(String, Image)> {
    let mut all = vec![("coat.shade".into(), stuff::shade())];
    let (w, h, rgba) = wusel_ui::files::decode(include_bytes!("../../wusel-menu/signs/wusel.webp")).unwrap_or_default();
    all.push(("coat.sign".into(), Image { w, h, rgba }));
    // (Widelands has a large one)
    let name = crate::name(game, folder, language, keep);
    all.extend(name.or_else(|| crate::logo(game, folder, language, false)).map(|i| ("coat.logo".into(), i)));
    all
}

/// Every page but the first stands as in our other looks, and so does the first of Wusel where it is
/// plain.
pub fn arrange(page: &Page, room: &Room, theme: &Theme, named: bool) -> Option<Node> {
    let (logo, sign) = (named.then(|| id("coat.logo")), Some(id("coat.sign")));
    (&*page.kind == "start").then(|| begin::arrange(page, room, theme, logo, sign).unwrap_or_else(|| front::arrange(page, room, theme, logo, sign)))
}

/// What is seen until the match behind the pages is there, and without one.
pub fn dark() -> [u8; 3] {
    [0x0b, 0x0d, 0x10]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GAMES;
    use wusel_ui::theme::{Look, Plate, contrast};

    fn read(game: GameId) -> Theme {
        let mut t = Theme::default();
        t.read(&theme(game)).unwrap();
        t
    }

    /// Whatever stands on one of the plates can be read, also on what is chosen and on the one button a page is about. (Their
    /// letters are large.)
    #[test]
    fn letters_differ_from_what_they_stand_on() {
        for game in GAMES {
            let t = read(game);
            let named = |n: &str| t.named.iter().find(|l| l.0 == n).map(|l| &l.1).unwrap();
            let see = |name: &str, l: &Look, least: f32| {
                for (fill, ink) in [(l.fill, l.ink), (l.fill2, l.ink), (l.fill, l.note), (l.fill2, l.note)] {
                    let c = contrast(fill, ink);
                    assert!(c >= least && fill[3] >= 0xf8, "{game:?} {name}: {c:.1}");
                }
            };
            for p in [Plate::Panel, Plate::Bar, Plate::Sheet, Plate::Button, Plate::Tab, Plate::Key, Plate::Card, Plate::Row, Plate::Field, Plate::Bubble] {
                see(&format!("{p:?}"), t.look(p), 7.0);
            }
            see("main", t.look(Plate::Main), 3.0);
            ["start", "dark", "small", "switch", "mark-quiet", "number", "line"].iter().for_each(|n| see(n, named(n), 7.0));
            ["warn", "mark"].iter().for_each(|n| see(n, named(n), 3.0));
            let chosen = contrast(t.chosen.fill.unwrap(), t.chosen.ink.unwrap());
            assert!(chosen >= 4.0, "{game:?} chosen: {chosen:.1}");
            for words in [t.accent, t.warn, t.good] {
                assert!(contrast(words, t.look(Plate::Panel).fill) >= 5.0, "{game:?}: {words:?}");
            }
        }
    }

    /// Only a few things have the colour of the game; whatever else there is looks the same in all of them.
    #[test]
    fn one_colour_is_the_games_own() {
        let (a, b) = (read(GameId::S1), read(GameId::S4));
        let same = [Plate::Panel, Plate::Sheet, Plate::Bar, Plate::Button, Plate::Tab, Plate::Card, Plate::Row, Plate::Field, Plate::Bubble, Plate::Groove];
        assert!(same.iter().all(|p| a.look(*p) == b.look(*p)));
        assert!([Plate::Main, Plate::Level].iter().all(|p| a.look(*p) != b.look(*p)) && a.chosen != b.chosen);
    }
}
