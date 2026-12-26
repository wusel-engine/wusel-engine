// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own menus for the games: all of them work in the same way and have the same sizes, and each game
//! gives them its colours and what they are made of. Nothing in them is cut out of a game's files
//! but its name, which stands above the entries of the start page.

use crate::{
    board::{self, Stage, Start, acts},
    calm::{Calm, DUSK},
    stuff::{self, CALM, DOWN, Hue, LIT, Made, Mood, Rim, Stuff, plate},
};
use std::{borrow::Cow, fmt::Write, path::Path};
use wusel_input::draw::Image;
use wusel_match::GameId;
use wusel_ui::{
    node::*,
    page::*,
    party,
    screen::Room,
    theme::{MEASURES, Plate, Role, Theme},
};

/// So large is the ground of a page before it begins again, in pixels.
const PAGE: (u32, u32) = (1344, 832);

/// Colours as they are written in a theme.
struct Coat {
    /// What the pages stand on, and buttons are made of: from its dark to its light places.
    board: (Made, u32, u32),
    button: (Made, u32, u32),
    /// The button a page is about, and what is chosen.
    main: u32,
    /// Lists and fields.
    field: u32,
    /// The metal around all of it: light, middle, dark.
    metal: [u32; 3],
    /// Around a line of a list.
    line: u32,
    round: f32,
    nails: bool,
    ink: u32,
    note: u32,
    title: u32,
}

impl Coat {
    fn rim(&self, wide: f32) -> Rim {
        let [light, middle, dark] = self.metal.map(hue);
        Rim { light, middle, dark, wide, round: self.round, nails: self.nails }
    }
}

fn coat(game: GameId) -> Coat {
    match game {
        GameId::S1 => Coat {
            board: (Made::Wood(4), 0x43_24_12, 0x86_54_2e),
            button: (Made::Wood(0), 0x6c_42_22, 0xb0_78_44),
            main: 0x33_67_1e,
            field: 0x3a_20_12,
            metal: [0xd9_a5_66, 0x8c_5a_2e, 0x2c_16_09],
            line: 0x75_48_24,
            round: 6.0,
            nails: true,
            ink: 0xff_f1_d0,
            note: 0xe6_cd_a0,
            title: 0xff_df_7a,
        },
        GameId::S2 => Coat {
            board: (Made::Marble([150.0, 176.0, 140.0]), 0x14_2c_24, 0x2e_54_43),
            button: (Made::Stone(1.5), 0x5e_4c_28, 0x95_7b_48),
            main: 0xa0_32_1e,
            field: 0x12_28_20,
            metal: [0xe4_cc_8b, 0xa0_85_49, 0x2e_26_10],
            line: 0x4a_76_62,
            round: 4.0,
            nails: true,
            ink: 0xf8_f4_dc,
            note: 0xc6_d6_bc,
            title: 0xf6_e0_96,
        },
        GameId::S3 => Coat {
            board: (Made::Stone(2.0), 0x10_1c_3a, 0x2a_42_72),
            button: (Made::Stone(1.6), 0x24_40_7c, 0x48_6e_b0),
            main: 0x85_57_08,
            field: 0x0b_14_30,
            metal: [0xf1_d2_7a, 0xb9_8d_32, 0x3b_2a_0c],
            line: 0x3c_58_98,
            round: 16.0,
            nails: false,
            ink: 0xff_ff_ff,
            note: 0xc4_d2_f2,
            title: 0xff_d9_64,
        },
        GameId::S4 => Coat {
            board: (Made::Stone(2.6), 0x2c_30_1a, 0x5c_60_3a),
            button: (Made::Stone(2.0), 0x4e_48_26, 0x84_79_48),
            main: 0x8e_2f_1c,
            field: 0x24_27_14,
            metal: [0xd8_cd_92, 0x8d_7f_45, 0x26_23_11],
            line: 0x70_73_44,
            round: 5.0,
            nails: true,
            ink: 0xff_f8_dc,
            note: 0xdc_d8_b0,
            title: 0xff_e9_a0,
        },
        GameId::Wl => Coat {
            board: (Made::Wood(5), 0x2c_1c_14, 0x5e_40_2c),
            button: (Made::Wood(0), 0x5a_3e_28, 0x92_6c_4a),
            main: 0x2c_5e_84,
            field: 0x2a_1b_12,
            metal: [0xc9_a9_7b, 0x7d_5c_39, 0x1c_11_0a],
            line: 0x6c_50_38,
            round: 8.0,
            nails: false,
            ink: 0xfc_f0_dc,
            note: 0xdc_c8_a8,
            title: 0xf6_cf_8c,
        },
    }
}

fn hue(c: u32) -> Hue {
    [16, 8, 0].map(|s| (c >> s & 255) as f32)
}

/// Its theme: the sizes, what all share, and its own colours.
pub fn theme(game: GameId) -> String {
    let c = coat(game);
    let mut t = [MEASURES, include_str!("coat.theme")].concat();
    let edges = format!("edges = {}", stuff::EDGE);
    // plate, and its pictures (as it is, with the focus, chosen, pressed)
    for (name, of) in [
        ("panel", ["panel", "", "", ""]),
        ("bar", ["panel", "", "", ""]),
        ("sheet", ["panel", "", "", ""]),
        ("button", ["button", "button-lit", "main", "button-down"]),
        ("main", ["main", "main-lit", "main-down", "main-down"]),
        ("tab", ["button", "button-lit", "main", "button-down"]),
        ("key", ["button", "button-lit", "main", "button-down"]),
        ("card", ["field", "field-lit", "main", "field"]),
        ("row", ["field", "field-lit", "main", "field"]),
        ("field", ["field", "field-lit", "field-lit", "field"]),
    ] {
        for (state, picture) in ["", "_focus", "_chosen", "_down"].iter().zip(of).filter(|p| !p.1.is_empty()) {
            _ = writeln!(t, "{name}.picture{state} = coat.{picture}");
        }
        _ = writeln!(t, "{name}.{edges}\n{name}.edge_scale = {}\n{name}.repeat = both\n{name}.shadow = 0", stuff::SCALE);
    }
    for name in ["panel", "sheet"] {
        _ = writeln!(t, "{name}.wide = coat.page\n{name}.wide_dusk = {DUSK}");
    }
    for name in ["panel", "bar", "sheet", "button", "main", "tab", "key", "card", "row", "field", "quiet", "strip", "bubble", "page"] {
        _ = writeln!(t, "{name}.ink = {:06x}\n{name}.note = {:06x}", c.ink, if ["button", "main", "tab", "key"].contains(&name) { c.ink } else { c.note });
    }
    _ = writeln!(t, "chosen.fill = none\nchosen.ink = {:06x}\nchosen.note = {:06x}", c.ink, c.ink);
    _ = writeln!(t, "accent = {0:06x}\nring_color = {0:06x}", c.title);
    _ = writeln!(t, "bubble.fill = {:06x}f4\nbubble.line_color = {:06x}\nlook.switch.line_color = {1:06x}\nlook.switch.ink = {:06x}", c.field, c.metal[1], c.ink);
    // (it lies on the picture of the start page)
    _ = writeln!(t, "look.version.fill = {0:06x}e6\nlook.version.fill2 = {0:06x}e6\nlook.version.line = 1\nlook.version.line_color = {1:06x}", c.field, c.metal[1]);
    for name in ["small", "version", "name"] {
        _ = writeln!(t, "look.{name}.ink = {:06x}\nlook.{name}.note = {0:06x}", c.ink);
    }
    _ = writeln!(t, "groove.fill = {:06x}\nlevel.fill = {:06x}\nknob.fill = {:06x}\nknob.line_color = {:06x}", c.field, c.main, c.metal[0], c.metal[2]);
    _ = writeln!(t, "groove.line = 2\ngroove.line_color = {:06x}\ngrip.fill = {:06x}\ngrip.fill2 = {0:06x}", c.metal[1], c.metal[0]);
    t
}

pub fn fonts() -> Vec<(String, Cow<'static, [u8]>)> {
    vec![
        ("coat-names".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-stone/assets/AlegreyaSC-ExtraBold.ttf"))),
        ("coat-text".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Medium.ttf"))),
        ("coat-strong".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-village/assets/AlegreyaSans-Bold.ttf"))),
    ]
}

/// What a large page stands on, with its frame: [`stuff::EDGE`] pixels at each side, each of them
/// [`stuff::SCALE`] units. Between them it goes on in itself.
pub fn ground(game: GameId) -> Image {
    let c = coat(game);
    let seed = seed(game);
    // (boards make a pattern: a page is of one piece)
    let one = Made::Wood(0);
    let kind = if matches!(c.board.0, Made::Wood(_)) { &one } else { &c.board.0 };
    let stuff = Stuff::new(kind, hue(c.board.1), hue(c.board.2), seed);
    stuff::page(&stuff.calm(PAGE, Calm { endless: true, seen: 0.75, bright: 0.86 }, seed), &c.rim(6.0), CALM, DUSK)
}

fn seed(game: GameId) -> u32 {
    game as u32 * 100 + 7
}

/// `folder`: where the game is, for its name.
pub fn pictures(game: GameId, folder: &Path, language: &str) -> Vec<(String, Image)> {
    let c = coat(game);
    let seed = seed(game);
    let of = |(kind, dark, light): &(Made, u32, u32), seed| Stuff::new(kind, hue(*dark), hue(*light), seed);
    let light = hue(c.metal[0]);
    let rim = |wide: f32| c.rim(wide);
    let plain = |c: u32, rough: f32, seed: u32| {
        let by = |k: f32| hue(c).map(|v| v * k);
        Stuff::new(&Made::Stone(rough), by(0.78), by(1.14), seed)
    };
    let (board, button) = (of(&c.board, seed), of(&c.button, seed + 40));
    let (main, field) = (plain(c.main, 1.2, seed + 60), plain(c.field, 0.6, seed + 80));
    let thin = |line: Hue| Rim { light: line, middle: line, dark: hue(c.field).map(|v| v * 0.5), wide: 2.0, round: c.round * 0.7, nails: false };
    let mut all: Vec<(String, Image)> = [
        ("panel", &board, rim(6.0), CALM),
        ("button", &button, rim(3.0), CALM),
        ("button-lit", &button, rim(3.0), LIT),
        ("button-down", &button, rim(3.0), DOWN),
        ("main", &main, rim(4.0), CALM),
        ("main-lit", &main, rim(4.0), LIT),
        ("main-down", &main, rim(4.0), DOWN),
        ("field", &field, thin(hue(c.line)), Mood { sunk: true, ..CALM }),
        ("field-lit", &field, thin(light), Mood { bright: 1.5, sunk: true }),
    ]
    .into_iter()
    .map(|(name, of, rim, mood)| (format!("coat.{name}"), plate(of, &rim, mood)))
    .collect();
    all.push(("coat.page".into(), ground(game)));
    all.extend(crate::logo(game, folder, language, false).map(|i| ("coat.logo".into(), i)));
    all
}

/// Every page but the first stands as in our other looks.
pub fn arrange(page: &Page, room: &Room, theme: &Theme, named: bool) -> Option<Node> {
    (&*page.kind == "start").then(|| start(page, room, theme, named))
}

/// The name of the game and the entries below it at the left; the last match and who is here at the
/// right.
fn start(page: &Page, room: &Room, theme: &Theme, named: bool) -> Node {
    let mut s = Start::of(page);
    (s.signs, s.size, s.letters) = (true, (34.0, 34.0), Role::Head);
    // what is seldom needed, and the way out, stand quietly below the others
    let mut few = Vec::new();
    if s.is_tidy() {
        few.append(&mut s.small);
        few.append(&mut s.last);
    }
    let mut stage = Stage::new(room);
    let (low, slim) = (room.h < 760.0, room.w < 1000.0);
    // (a phone lying on its side, whose buttons are high for a finger)
    let flat = low || room.touch && room.h < 900.0;
    let edge = if low || slim { 16.0 } else { 44.0 };
    let gap = if low { 8.0 } else { 12.0 };

    let widest = few.iter().map(|i| board::wide(&i.name, Role::Label, theme)).fold(0.0, f32::max) + 30.0 + theme.gap + 34.0;
    // (two of them side by side are as wide as one of the others; where there is room every page of
    // this kind has the same width, so that nothing moves from one to the next)
    let least_broad = if slim { 440.0f32 } else { 600.0 };
    let broad = s.broad(least_broad.max(2.0 * widest + 8.0), 1.0, theme).min(room.w - 2.0 * edge).min(660.0);
    let x = if slim { (room.w - broad) / 2.0 } else { edge };
    let news = s.news.filter(|i| i.rank == Rank::Main);
    let top = edge * 0.6;
    // (a narrow page has what is new above the name)
    let above = if slim && s.news.is_some() { 60.0 + gap } else { 0.0 };
    let name = if low { 84.0 } else { 150.0 };
    let switch = if s.switch.is_some() { board::SWITCH_BELOW } else { 0.0 };
    let party_high = if s.party.is_some() { 176.0 } else { 0.0 };
    let from = top + above + name + switch + gap;
    let to = room.h - edge * 0.6 - if slim && party_high > 0.0 { party_high + gap } else { 0.0 };

    let least = 58f32.max(room.finger);
    let small = if s.small.is_empty() { 0.0 } else { s.small_high(least, theme) + 2.0 * gap };
    let few_high = 50f32.max(room.finger);
    let side = 500f32.min(room.w - 2.0 * edge);
    let right = room.w - edge - side;
    // (all of them in one line where the page is low, below everything else if need be: the others
    // need the height)
    let quiet = |broad: f32, most: f32| {
        let wide = if flat { most } else { broad.max(2.0 * widest + 8.0).min(most) };
        let half = if flat { few.len().div_ceil(2) } else { 2 };
        let columns = [few.len(), half, 2].into_iter().find(|n| *n > 0 && (widest + 8.0) * *n as f32 - 8.0 <= wide).unwrap_or(1);
        let lines = few.len().div_ceil(columns) as f32;
        (columns, if few.is_empty() { 0.0 } else { lines * (few_high + 8.0) + 2.0 * gap })
    };
    // the last match, with its picture where there is room for that: beside the others, which are
    // narrower then if they need two columns, and never over them
    let last = s.all.iter().position(|i| i.id == id("continue") && i.pic.is_some());
    let last = last.filter(|_| room.w >= 1240.0 && room.h >= 640.0).map(|n| (n, s.all.remove(n)));
    let beside = right - x - 24.0;
    let half = ((beside - gap) / 2.0).floor().min(broad);
    let one = (s.all.len() + s.last.len()) as f32 * (least + gap + 1.0) + small + 24.0 <= to - from - quiet(broad, beside).1;
    let (last, broad) = match last {
        Some((_, i)) if one && beside >= broad => (Some(i), broad),
        Some((_, i)) if !one && half >= s.broad(300.0, 1.0, theme) => (Some(i), half),
        Some((n, i)) => {
            s.all.insert(n, i);
            (None, broad)
        }
        None => (None, broad),
    };
    // (who is here takes the room of the last match, if there is none)
    let party = flat && !slim && last.is_none() && s.party.is_some() && half >= s.broad(300.0, 1.0, theme);
    let broad = if party { half } else { broad };
    let lines = (s.all.len() + s.last.len()) as f32;
    let most = match last {
        _ if slim => broad,
        Some(_) => beside,
        None if party => beside,
        None => room.w - 2.0 * edge,
    };
    let most = most.min(2.0 * broad + gap);
    let (columns, below) = quiet(broad, if last.is_some() { beside } else if flat && !slim { room.w - 2.0 * edge } else { most });
    let to = to - below;

    let title = if named {
        let mut n = picture(id("coat.logo"), broad, name);
        if let Kind::Picture { fit, .. } = &mut n.kind {
            *fit = Fit::Whole;
        }
        n
    } else {
        column(vec![title(&page.title).lines(1).centered().wide()]).align(Align::Stretch, Align::Center)
    };
    stage.put(title, x, top + above, broad, name);
    if let Some(i) = s.switch {
        stage.switch(i, Some((x, top + above, broad, name)), room, theme);
    }

    let high = ((to - from - small - 24.0) / lines.max(1.0) - gap - 1.0).clamp(least, least.max(82.0));
    let dress = |i: &Item, n: Node| n.plate(if i.rank == Rank::Main && i.id == id("continue") { Plate::Main } else { Plate::Button });
    let (list, wide, needed) = s.entries(page.id.at(1), (broad, high), (gap, 0.0), (most, to - from), theme, dress);
    let y = from + ((to - from - needed) * 0.3).max(0.0);
    stage.put(list, x, y, wide, needed);
    if !few.is_empty() {
        let of = |i: &&Item| {
            let word = label(&i.name).lines(1).wide();
            acts(i, press(i.id, row(vec![sign(i.sign.unwrap_or(Sign::Right), 30.0), word])).look("small")).height(Len::Units(few_high)).wide()
        };
        let lines = few.chunks(columns).map(|some| row(some.iter().map(of).collect()).gap(8.0)).collect();
        // (as wide as the others, if the names only nearly fit: there is some air in them)
        let need = (widest + 8.0) * columns as f32 - 8.0;
        let wide = if need <= wide.max(broad) * 1.08 { wide.max(broad) } else { need };
        stage.put(column(lines).gap(8.0), x, y + needed + 2.0 * gap, wide.min(if last.is_some() { beside } else { room.w }), below - 2.0 * gap);
    }

    let free = !slim && right >= x + wide + 24.0;
    // (who is here stands above such a line)
    let above = if flat && !slim && last.is_none() { below } else { 0.0 };
    if let Some(i) = last {
        let look = theme.look(Plate::Panel);
        let inner = side - 2.0 * look.pad_x;
        let line = |r: Role| theme.texts[r as usize].size * theme.texts[r as usize].line;
        let picture_high = (inner * 0.56).min(room.h - 470.0 - party_high).max(120.0);
        let mut kids = vec![picture(i.pic.unwrap_or_default(), inner, picture_high).wide()];
        if !i.note.is_empty() {
            kids.push(note(&i.note).lines(2).wide());
        }
        let on = row(vec![sign(i.sign.unwrap_or(Sign::Right), 34.0), label(&i.name).role(Role::Head).lines(1).centered().wide()]);
        kids.push(acts(i, press(i.id, on).plate(Plate::Main)).least(0.0, 76.0).wide());
        let h = picture_high + 76.0 + 2.0 * line(Role::Note) + 2.0 * look.pad_y + 34.0;
        let y = ((room.h - h) * 0.45).min(room.h - h - party_high - edge).max(90.0);
        stage.put(column(kids).gap(12.0).plate(Plate::Panel), right, y, side, h);
    }
    if let Some(p) = s.party {
        let (w, x) = if slim { (broad, x) } else { (side, right) };
        let n = column(vec![party::arrange(p, w, 84.0, &Default::default())]).align(Align::Stretch, Align::End);
        if free || slim {
            stage.put(n, x, room.h - party_high - edge * 0.6 - above, w, party_high);
        } else {
            // (beside the name of the game)
            stage.put(n, room.w - edge - w.min(room.w - broad - 3.0 * edge), 76.0, w.min(room.w - broad - 3.0 * edge), party_high);
        }
    }
    // what is new, and which version this is
    if let Some(i) = s.news {
        let w = (board::wide(&i.name, Role::Label, theme) * 1.1 + 110.0).min(room.w - 2.0 * edge);
        // (a star only where there is something to read)
        let star = i.sign.map(|s| sign(s, 28.0));
        let n = row(star.into_iter().chain([label(&i.name).lines(1).centered().wide()]).collect());
        let n = acts(i, press(i.id, n).plate(if news.is_some() { Plate::Main } else { Plate::Button }));
        let x = if slim { (room.w - w) / 2.0 } else { room.w - edge - w };
        stage.put(n, x, top, w, 58f32.max(room.finger));
    }
    stage.done()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GAMES;

    #[test]
    fn their_themes_can_be_read() {
        for game in GAMES {
            Theme::default().read(&theme(game)).unwrap();
        }
    }

    /// Whatever stands on one of the plates can be read.
    #[test]
    fn letters_differ_from_what_they_stand_on() {
        let light = |c: Hue| {
            let of = |v: f32| if v / 255.0 <= 0.04045 { v / 255.0 / 12.92 } else { ((v / 255.0 + 0.055) / 1.055).powf(2.4) };
            0.2126 * of(c[0]) + 0.7152 * of(c[1]) + 0.0722 * of(c[2])
        };
        for game in GAMES {
            let c = coat(game);
            let all = pictures(game, Path::new(""), "en");
            for (name, i) in &all {
                if name.ends_with("-lit") && name.contains("button") {
                    continue;
                }
                let (mut sum, mut n) = ([0.0; 3], 0.0);
                for y in 40..i.h - 40 {
                    for x in 40..i.w - 40 {
                        let p = &i.rgba[((y * i.w + x) * 4) as usize..];
                        sum = [0, 1, 2].map(|k| sum[k] + f32::from(p[k]));
                        n += 1.0;
                    }
                }
                let ground = light(sum.map(|v| v / n));
                for ink in [c.ink, if name.contains("panel") || name.contains("page") { c.note } else { c.ink }] {
                    let contrast = (light(hue(ink)) + 0.05) / (ground + 0.05);
                    assert!(contrast >= 4.5, "{game:?} {name}: {contrast:.1}");
                }
            }
        }
    }
}
