// SPDX-License-Identifier: GPL-3.0-or-later

//! The one look of what lies over a match: a dark ground through which the land shows a little, a thin line around it,
//! round corners and light letters, as in the window with the statistics. Labels let more of the land through than
//! signs and windows, but their letters never do.
//!
//! In a match of Settlers IV with our own interface all of it has the colours of our menus instead ([`of`]): they are
//! read from the theme of those, so that both look alike whatever changes there.

use crate::sprite::{Atlas, Batch, SpriteRef};
use std::{collections::HashMap, sync::LazyLock};
use wusel_match::GameId;
use wusel_ui::theme::{Plate, Theme};

/// As in `statistics.theme` of `wusel-menu` (a test compares them).
pub(crate) const GROUND: [u8; 4] = [0x16, 0x1b, 0x13, 0xf6];
const LABEL: [u8; 3] = [0x10, 0x13, 0x0d];
pub(crate) const AROUND: [u8; 4] = [0x8d, 0x73, 0x37, 0xd0];
pub(crate) const INK: [u8; 3] = [0xf4, 0xee, 0xd9];
pub(crate) const QUIET: [u8; 3] = [0xc9, 0xc3, 0xa9];
/// The name of a thing, and what one should notice.
pub(crate) const NAME: [u8; 3] = [0xff, 0xe7, 0xa3];
pub(crate) const NOTICE: [u8; 3] = [0xff, 0xd9, 0x8a];
/// That somebody has cheats: the only red over a match beside an attack.
pub(crate) const CHEATS: [u8; 3] = [0xff, 0x5a, 0x48];
/// How dark the ground of a label is. (Light is mixed, not the numbers of colours: for the eye this is three quarters.)
const DARK: u8 = 0xf0;

/// The sides a box has: one that hangs at the edge of the screen has none there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sides {
    pub left: bool,
    pub top: bool,
    pub right: bool,
    pub bottom: bool,
}

pub(crate) const ALL: Sides = Sides { left: true, top: true, right: true, bottom: true };

/// How round the corners of a box are, how thick its line is, and the colours of the ground and of the line.
pub(crate) type Look = (u32, u32, [u8; 4], [u8; 4]);
/// What stays there, and what comes and goes.
pub(crate) const SIGN: Look = (12, 2, GROUND, AROUND);
pub(crate) const TIP: Look = (8, 1, [LABEL[0], LABEL[1], LABEL[2], DARK], AROUND);

/// A button, that under the pointer, and the chosen one; and the letters on that.
pub(crate) const BUTTON: Look = (8, 1, [0x3d, 0x45, 0x29, 0xe8], [0x5d, 0x67, 0x40, 0xff]);
pub(crate) const OVER: Look = (8, 1, [0x55, 0x60, 0x3a, 0xff], [0xff, 0xd7, 0x6a, 0xff]);
pub(crate) const CHOSEN: Look = (8, 1, [0x5a, 0x54, 0x23, 0xf0], [0xc9, 0x8f, 0x2e, 0xff]);

/// What one writes in, and the rail.
pub(crate) const DEEP: [u8; 4] = [0x0b, 0x0e, 0x09, 0xb0];

/// All colours there are, and the boxes made of them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Coat {
    pub ground: [u8; 4],
    pub around: [u8; 4],
    pub ink: [u8; 3],
    pub quiet: [u8; 3],
    /// The name of a thing, and the letters on what is chosen.
    pub name: [u8; 3],
    /// What one should notice.
    pub notice: [u8; 3],
    /// Words that differ from the others without being a warning: what it is now.
    pub mark: [u8; 3],
    /// The signs on buttons, and the one under the pointer.
    pub sign_ink: [u8; 3],
    pub sign_lit: [u8; 3],
    pub sign: Look,
    pub tip: Look,
    pub button: Look,
    pub over: Look,
    pub chosen: Look,
    pub deep: [u8; 4],
    /// What grows or moves in that.
    pub level: [u8; 4],
    pub grip: [u8; 4],
    /// A handle that is held, and the field somebody writes in.
    pub lit: [u8; 4],
    /// The open one of several lists, and behind how much is new in another.
    pub open: [u8; 4],
    pub new: [u8; 4],
    /// The letters of the messages: what somebody says, what the game tells, what matters less, the time, what
    /// stands in the field until somebody writes, and that a line is for everybody.
    pub said: [u8; 3],
    pub told: [u8; 3],
    pub plain: [u8; 3],
    pub when: [u8; 3],
    pub waits: [u8; 3],
    pub to_all: [u8; 3],
    /// It is that of our menus.
    pub ours: bool,
}

/// Over every match but those of Settlers IV, and there with the interface of the original.
pub(crate) const USUAL: Coat = Coat {
    ground: GROUND,
    around: AROUND,
    ink: INK,
    quiet: QUIET,
    name: NAME,
    notice: NOTICE,
    mark: NAME,
    sign_ink: [226, 170, 52],
    sign_lit: [255, 232, 140],
    sign: SIGN,
    tip: TIP,
    button: BUTTON,
    over: OVER,
    chosen: CHOSEN,
    deep: DEEP,
    level: [NOTICE[0], NOTICE[1], NOTICE[2], 0xff],
    grip: [0x5f, 0x56, 0x36, 0xff],
    lit: AROUND,
    open: [0x3a, 0x38, 0x20, 0xff],
    new: [0x2d, 0x4a, 0x34, 0xff],
    said: [0xe6, 0xe2, 0xd4],
    told: [0xd8, 0xd1, 0xb4],
    plain: [0xb9, 0xbd, 0xb8],
    when: [0xa5, 0xa0, 0x8b],
    waits: [0x8f, 0x90, 0x88],
    to_all: [0xa9, 0xa2, 0x84],
    ours: false,
};

/// That of our menus for Settlers IV.
static OURS: LazyLock<Coat> = LazyLock::new(|| {
    let mut theme = Theme::default();
    // (our own file belongs to the program: a mistake shows in the tests)
    if let Err(e) = theme.read(&wusel_skin_glass::coat::theme(GameId::S4)) {
        log::error!("our theme over a match, {e}");
    }
    Coat::of(&theme)
});

/// That of a match of this game.
pub(crate) fn of(game: Option<GameId>) -> &'static Coat {
    if game == Some(GameId::S4) && is_ours() { &OURS } else { &USUAL }
}

/// Settlers IV has our own interface, and not that of the original.
pub(crate) fn is_ours() -> bool {
    crate::options::value("overview") != 0
}

fn rgb(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

/// Light between two colours.
fn between(a: [u8; 3], b: [u8; 3]) -> [u8; 3] {
    std::array::from_fn(|i| ((u16::from(a[i]) + u16::from(b[i])) / 2) as u8)
}

impl Coat {
    fn of(theme: &Theme) -> Coat {
        let [panel, bubble, button, field] = [Plate::Panel, Plate::Bubble, Plate::Button, Plate::Field].map(|p| theme.look(p));
        let (ink, quiet) = (rgb(panel.ink), rgb(panel.note));
        let own = theme.chosen.fill.unwrap_or(button.fill);
        let edge = theme.chosen.line_color.unwrap_or(button.line_color);
        let (dim, accent) = (between(quiet, rgb(panel.fill)), rgb(theme.accent));
        Coat {
            ground: panel.fill,
            around: panel.line_color,
            ink,
            quiet,
            name: theme.chosen.ink.map_or(ink, rgb),
            notice: rgb(theme.warn),
            mark: accent,
            sign_ink: ink,
            sign_lit: accent,
            sign: (SIGN.0, 1, panel.fill, panel.line_color),
            tip: (TIP.0, 1, [bubble.fill[0], bubble.fill[1], bubble.fill[2], DARK], bubble.line_color),
            button: (BUTTON.0, 1, button.fill, button.line_color),
            over: (OVER.0, 1, button.fill, theme.ring_color),
            chosen: (CHOSEN.0, 1, own, edge),
            deep: field.fill,
            level: own,
            grip: theme.look(Plate::Grip).fill,
            lit: theme.ring_color,
            open: own,
            new: own,
            said: ink,
            told: between(ink, quiet),
            plain: quiet,
            when: between(quiet, dim),
            waits: between(quiet, dim),
            to_all: quiet,
            ours: true,
        }
    }
}

/// The same where everything is so many times as large.
pub(crate) fn larger((round, thick, ground, around): Look, k: f32) -> Look {
    let times = |v: u32| (v as f32 * k).round().max(1.0) as u32;
    (times(round), times(thick), ground, around)
}

/// The pictures of boxes that have been drawn.
#[derive(Default)]
pub(crate) struct Boxes(HashMap<Look, SpriteRef>);

/// The smallest box: drawn larger its corners stay as they are.
fn picture((round, thick, ground, around): Look) -> (u32, Vec<u8>) {
    let side = 2 * round.max(thick) + 4;
    let half = side as f32 / 2.0;
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let [x, y] = [n % side, n / side].map(|v| (v as f32 + 0.5 - half).abs() - half + round as f32);
        let d = x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0) - round as f32;
        let within = (0.5 - d).clamp(0.0, 1.0);
        let line = if thick == 0 { 0.0 } else { (d + thick as f32 + 0.5).clamp(0.0, 1.0) };
        let c: [f32; 4] = std::array::from_fn(|i| f32::from(ground[i]) * (1.0 - line) + f32::from(around[i]) * line);
        out.extend([c[0], c[1], c[2], c[3] * within].map(|v| v.round() as u8));
    }
    (side, out)
}

/// Its pieces along one side: from where and how much of the picture, and where that is drawn and how long.
fn along(side: f32, corner: f32, long: f32, first: bool, last: bool) -> Vec<([f32; 2], [f32; 2])> {
    let corner = corner.min((long / 2.0).floor());
    let (from, to) = (if first { corner } else { 0.0 }, if last { long - corner } else { long });
    let mut all = Vec::with_capacity(3);
    if first {
        all.push(([0.0, corner], [0.0, corner]));
    }
    all.push(([side / 2.0 - 1.0, 2.0], [from, to - from]));
    if last {
        all.push(([side - corner, corner], [to, corner]));
    }
    all
}

impl Boxes {
    pub fn draw(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), atlas: &mut Atlas, batch: &mut Batch, look: Look, [x, y, w, h]: [f32; 4], sides: Sides) {
        let s = *self.0.entry(look).or_insert_with(|| {
            let (side, rgba) = picture(look);
            atlas.add(device, queue, side, side, &rgba, [0.0; 2])
        });
        let (side, corner) = (s.size[0], look.0.max(look.1) as f32 + 1.0);
        for (cut_y, at_y) in along(side, corner, h, sides.top, sides.bottom) {
            for (cut_x, at_x) in along(side, corner, w, sides.left, sides.right) {
                batch.push_part(&s, [cut_x[0], cut_y[0], cut_x[1], cut_y[1]], [x + at_x[0], y + at_y[0], at_x[1], at_y[1]], [255; 4]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_like_the_statistics() {
        let theme = include_str!("../../wusel-menu/src/statistics.theme");
        let has = |key: &str, c: &[u8]| {
            let word: String = c.iter().map(|v| format!("{v:02x}")).collect();
            let line = theme.lines().find_map(|l| l.strip_prefix(key)?.trim().strip_prefix('=')).map(str::trim);
            assert_eq!(line, Some(word.as_str()), "{key}");
        };
        has("panel.fill ", &GROUND);
        has("panel.line_color", &AROUND);
        has("panel.ink", &INK);
        has("panel.note", &QUIET);
        has("chosen.ink", &NAME);
        has("button.fill ", &BUTTON.2);
        has("button.line_color", &BUTTON.3[..3]);
        has("focus.fill", &OVER.2[..3]);
        has("focus.line_color", &OVER.3[..3]);
        has("chosen.line_color", &CHOSEN.3[..3]);
        has("accent", &NOTICE);
        assert!(theme.lines().any(|l| l.starts_with("bubble.fill ") && l.contains(&LABEL.map(|v| format!("{v:02x}")).concat())));
    }

    /// A match of Settlers IV looks like our menus with our interface, and like before with that of the original; the
    /// other games never do.
    #[test]
    fn only_our_interface_has_the_colours_of_our_menus() {
        for game in [None, Some(GameId::S1), Some(GameId::S2), Some(GameId::S3), Some(GameId::Wl)] {
            assert_eq!(*of(game), USUAL, "{game:?}");
        }
        let four = of(Some(GameId::S4));
        assert_eq!((four.ours, *four == USUAL), (is_ours(), !is_ours()));
        let mut theme = Theme::default();
        theme.read(&wusel_skin_glass::coat::theme(GameId::S4)).unwrap();
        assert_eq!((OURS.ground, OURS.ink), (theme.look(Plate::Panel).fill, rgb(theme.look(Plate::Panel).ink)));
        assert_eq!(Some(OURS.chosen.2), theme.chosen.fill);
    }

    /// Letters can be read on whatever they stand on.
    #[test]
    fn letters_can_be_read_in_both() {
        use wusel_ui::theme::contrast;
        for c in [&USUAL, &*OURS] {
            let opaque = |c: [u8; 4]| [c[0], c[1], c[2], 255];
            let see = |ground: [u8; 4], ink: [u8; 3], least: f32| {
                let has = contrast(opaque(ground), [ink[0], ink[1], ink[2], 255]);
                assert!(has >= least, "{} {ink:?} on {ground:?}: {has:.1}", c.ours);
            };
            for ink in [c.ink, c.quiet, c.name, c.notice, c.mark, c.said, c.told, c.plain, c.when] {
                see(c.ground, ink, 4.5);
            }
            for look in [c.button, c.over, c.tip] {
                [c.ink, c.name].iter().for_each(|ink| see(look.2, *ink, 4.5));
            }
            [c.chosen.2, c.open].iter().for_each(|ground| see(*ground, c.name, 4.0));
            see(c.deep, c.waits, 3.0);
        }
    }

    /// The pieces lie side by side without a gap, whatever size a box has and wherever it hangs.
    #[test]
    fn a_box_has_no_gaps() {
        for (long, first, last) in [(400.0, true, true), (28.0, false, true), (28.0, true, true), (17.0, true, true), (90.0, true, false), (90.0, false, false)] {
            let all = along(28.0, 13.0, long, first, last);
            let end = all.iter().fold(0.0, |end, (cut, at)| {
                assert_eq!(at[0], end, "{long}");
                assert!(cut[0] >= 0.0 && cut[0] + cut[1] <= 28.0);
                end + at[1]
            });
            assert_eq!((end, all.len()), (long, 1 + usize::from(first) + usize::from(last)));
        }
        let (side, rgba) = picture(TIP);
        let alpha = |x: u32, y: u32| rgba[((y * side + x) * 4 + 3) as usize];
        assert_eq!((alpha(0, 0), alpha(side / 2, side / 2), alpha(side / 2, 0)), (0, DARK, AROUND[3]));
    }
}
