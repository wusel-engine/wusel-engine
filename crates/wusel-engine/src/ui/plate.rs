//! What our own buttons in the side panel look like: like the game's. It has no blank button for
//! words, so a plate is cut out of the grounds of its pages: the golden frame above a workshop's
//! page, and, where a button is held or chosen, the dark field for a save's name. What is on or
//! off has the box of the game's options, one of several the round mark, more and less its arrows.

use super::glance::{CHOSEN, UNDER, outline};
use super::sidebars::Member;
use super::signs::{self, Sign};
use super::{Extra, Held, Local, Ui};
use crate::objects::{Sets, SpriteCache};
use crate::sprite::{Batch, SpriteRef};
use crate::text::{Align, TextRenderer};

/// How a line of ours is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Look {
    /// Words on a plate, which is sunk while it is held or chosen. Only the words if there is
    /// nothing to click.
    Plate,
    /// On or off, with the words beside it.
    Switch,
    /// One of several, with the words beside it.
    Choice,
    /// A button of the game, as it is and pressed.
    Picture(u16, u16),
    /// One of them three times below each other, the first moved so far down.
    Thrice(u16, u16, f32),
    /// How strong a computer player is, from 1 to 3.
    Level(u8),
    /// The golden line between the parts of a page.
    Line,
    /// The picture of somebody, as large as there is room.
    Who(Member),
    /// A sign of ours; with words, both stand in a box of their own.
    Sign(Sign),
    /// A box as those in the side panel.
    Box,
    /// A small picture of this good, with the words beside it.
    Good(u8),
    /// Words that are struck through unless it is on. `held`: somebody pulls them.
    Name { held: bool },
    /// Somebody as the pictures of the overview are drawn; `None`: three soldiers, who stand for all.
    Sunken(Option<Member>),
    /// The small gem of the game's menus that points up or down, in the middle of its place.
    Gem { up: bool },
}

/// The page in whose ground it lies, and where (x, y, width, height).
type Cut = (usize, [f32; 4]);
const RAISED: Cut = (19, [6.0, 9.0, 192.0, 26.0]);
const SUNK: Cut = (33, [19.0, 260.0, 150.0, 24.0]);
/// Off and on, and how wide.
const SWITCH: (u16, u16, f32) = (216, 217, 20.0);
const CHOICE: (u16, u16, f32) = (324, 323, 17.0);

/// The rows of `Look::Line`, from the top.
const GOLD: [[u8; 4]; 4] = [[140, 138, 115, 255], [239, 186, 115, 255], [0, 0, 0, 255], [0, 0, 0, 200]];

/// The line through the name of what is not there.
const STRUCK: [u8; 4] = [255, 214, 120, 255];

/// So much smaller words may become to fit.
pub(super) const SMALLEST: f32 = 0.8;

/// The parts of a length of `len` cut out of one of `have` (to, how long, from, how long): both
/// ends as they are, and what is missing between them stretched.
fn parts(len: f32, have: f32) -> Vec<[f32; 4]> {
    let first = (len.min(have) / 2.0).ceil();
    let last = len.min(have) - first;
    let mut all = vec![[0.0, first, 0.0, first], [len - last, last, have - last, last]];
    if len > have {
        all.push([first, len - have, first - 1.0, 2.0]);
    }
    all
}

/// Where the words of `e` have room (x, y, width, height).
pub(super) fn room(e: &Extra) -> [f32; 4] {
    let [x, y, w, h] = e.rect;
    let left = match e.look {
        Look::Switch => SWITCH.2 + 2.0,
        Look::Choice => CHOICE.2 + 4.0,
        Look::Sign(_) => 26.0,
        Look::Good(_) => h + 3.0,
        Look::Name { .. } => return [x + 4.0, y, w - 8.0, h],
        Look::Plate if !e.clear && (e.clickable() || e.on) => return [x + 5.0, y, w - 10.0, h],
        _ => return [x + 3.0, y, w - 6.0, h],
    };
    [x + left, y, w - left, h]
}

fn plate(batch: &mut Batch, s: &SpriteRef, cut: [f32; 4], r: [f32; 4]) {
    for [x, w, from, wide] in parts(r[2], cut[2]) {
        for [y, h, top, high] in parts(r[3], cut[3]) {
            batch.push_part(s, [cut[0] + from, cut[1] + top, wide, high], [r[0] + x, r[1] + y, w, h], [255; 4]);
        }
    }
}

impl Ui {
    /// How the words of `e` are set: in the middle or not, and how much smaller to fit.
    pub(super) fn set_words(&mut self, e: &Extra) -> (Align, f32) {
        let middle = e.center || (e.look == Look::Plate && e.clickable() && !e.clear);
        let wide = e.text.split('\n').map(|l| self.text.line_width(l, e.font)).fold(1.0, f32::max);
        let align = if e.right { Align::Right } else if middle { Align::Center } else { Align::Left };
        (align, (room(e)[2] / wide).clamp(SMALLEST, 1.0))
    }

    /// Lines and buttons of ours on the pages of the panel.
    pub(super) fn draw_extras(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cache: &mut SpriteCache,
        sets: &mut Sets,
        batch: &mut Batch,
        white: &SpriteRef,
    ) {
        let (px, py) = self.pointer;
        for e in self.extras.clone() {
            let over = e.clickable() && e.contains(px, py);
            let held = over && matches!(self.held, Some(Held::Extra(r)) if r == e.rect);
            let [x, y, w, h] = e.rect;
            if let Some(percent) = e.bar {
                super::health_bar(batch, white, e.rect, percent as f32, false);
                continue;
            }
            if e.clear {
                if e.on || over {
                    outline(batch, white, e.rect, if e.on { CHOSEN } else { UNDER });
                }
                if e.text.is_empty() {
                    continue;
                }
            }
            if let Look::Level(step) = e.look {
                self.signs.draw((device, queue), cache, batch, Sign::Level(step), super::people::colour(step), e.rect);
                continue;
            }
            if let Look::Who(who) = e.look {
                let picture = self.member_picture((device, queue), cache, sets, who);
                crate::guise::into_frame(batch, &picture, e.rect);
                continue;
            }
            if let Look::Sign(sign) = e.look {
                // (the hook and the pencil have no plate around them, and little room)
                let edge = if matches!(e.local, Some(Local::Customise | Local::EditSlots)) { 2.0 } else { 6.0 };
                let side = (w.min(h) - edge).round();
                let (left, colour) = match e.text.is_empty() {
                    true => (((w - side) / 2.0).round(), if e.off { signs::PALE } else if e.on || over { signs::BRIGHT } else { signs::GOLD }),
                    false => {
                        self.draw_box((device, queue), cache, sets, batch, e.rect);
                        (10.0, if over { signs::BRIGHT } else { signs::GOLD })
                    }
                };
                self.signs.draw((device, queue), cache, batch, sign, colour, [x + left, y + ((h - side) / 2.0).round(), side, side]);
                if e.text.is_empty() {
                    continue;
                }
            }
            if let Look::Sunken(who) = e.look {
                self.draw_sunken((device, queue), cache, sets, batch, e.rect, who);
                continue;
            }
            if let Look::Gem { up } = e.look {
                self.draw_gem((device, queue), cache, sets, batch, e.rect, up, over);
                continue;
            }
            if e.look == Look::Box {
                self.draw_panel_box((device, queue), cache, sets, batch, e.rect);
                continue;
            }
            if let Look::Name { held } = e.look {
                let (r, (align, k)) = (room(&e), self.set_words(&e));
                self.text.draw_styled(device, queue, &mut cache.atlas, batch, &e.text, e.font, r, align, true, k, true, !e.on);
                if !e.on {
                    let long = self.text.line_width(&e.text, e.font) * k;
                    let left = if matches!(align, Align::Center) { r[0] + (r[2] - long) / 2.0 } else { r[0] };
                    batch.push_rect(white, [(left - 2.0).round(), y + (h / 2.0).round(), (long + 4.0).round(), 1.0], STRUCK);
                }
                if held || over {
                    outline(batch, white, [x, y + 3.0, w, h - 6.0], if held { CHOSEN } else { UNDER });
                }
                continue;
            }
            if e.look == Look::Line {
                for (i, colour) in GOLD.into_iter().enumerate() {
                    batch.push_rect(white, [x, y + i as f32, w, 1.0], colour);
                }
                continue;
            }
            if e.local == Some(Local::Help) {
                self.draw_question(device, queue, cache, batch, &e);
                continue;
            }
            // (its own picture and where it stands)
            let mark = match e.look {
                Look::Plate | Look::Level(_) | Look::Line | Look::Who(_) | Look::Sign(_) | Look::Box | Look::Good(_) | Look::Name { .. } | Look::Sunken(_) | Look::Gem { .. } => None,
                Look::Switch | Look::Choice => {
                    let (off, on, wide) = if e.look == Look::Switch { SWITCH } else { CHOICE };
                    Some((if e.on { on } else { off }, [x, y + ((h - wide) / 2.0).round()]))
                }
                Look::Picture(up, down) | Look::Thrice(up, down, _) => Some((if held { down } else { up }, [x, y])),
            };
            let Some(gfx) = sets.get(self.set) else { continue };
            if let Look::Good(good) = e.look {
                let icon = self.good_icon.get(&good).copied();
                if let Some(s) = icon.and_then(|image| self.image(device, queue, cache, gfx, image, 0)) {
                    let k = (h / s.size[0].max(s.size[1])).min(1.0);
                    let (wide, high) = ((s.size[0] * k).round(), (s.size[1] * k).round());
                    batch.push_rect(&s, [x + ((h - wide) / 2.0).round(), y + ((h - high) / 2.0).round(), wide, high], [255; 4]);
                }
            }
            if let Some((image, mut at)) = mark {
                if let Some(s) = self.image(device, queue, cache, gfx, image, if e.off { 2 } else { over as u8 }) {
                    if matches!(e.look, Look::Picture(..) | Look::Thrice(..)) {
                        at = [x + ((w - s.size[0]) / 2.0).round(), y + ((h - s.size[1]) / 2.0).round()];
                    }
                    match e.look {
                        Look::Thrice(.., first) => (0..3).for_each(|i| batch.push(&s, [at[0], at[1] + first + i as f32 * 7.0], [255; 4])),
                        _ => batch.push(&s, at, [255; 4]),
                    }
                }
            } else if e.look == Look::Plate && !e.clear && (e.clickable() || e.on) {
                let (page, cut) = if e.on || held { SUNK } else { RAISED };
                let ground = self.container(page).map(|c| c.background);
                if let Some(s) = ground.and_then(|image| self.image(device, queue, cache, gfx, image, over as u8)) {
                    plate(batch, &s, cut, e.rect);
                }
            }
            let mut r = room(&e);
            if held && mark.is_none() && !e.clear {
                (r[0], r[1]) = (r[0] + 1.0, r[1] + 1.0);
            }
            if e.wrap {
                self.draw_text(device, queue, cache, batch, &e.text, e.font, r, 7, false);
                continue;
            }
            let (align, k) = self.set_words(&e);
            let lines: Vec<&str> = e.text.split('\n').collect();
            let high = if lines.len() > 1 { TextRenderer::line_height(e.font) } else { h };
            // (on a button they are in the middle of its height, too)
            let above = if e.clickable() { ((h - lines.len() as f32 * high) / 2.0).max(0.0).round() } else { 0.0 };
            for (i, line) in lines.into_iter().enumerate() {
                let r = [r[0], r[1] + above + i as f32 * high, r[2], high];
                self.text.draw_styled(device, queue, &mut cache.atlas, batch, line, e.font, r, align, true, k, true, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plate_keeps_its_frame() {
        for (len, have) in [(17.0, 192.0), (176.0, 192.0), (192.0, 192.0), (230.0, 192.0), (25.0, 24.0), (3.0, 24.0)] {
            let mut all = parts(len, have);
            all.retain(|p| p[1] > 0.0);
            all.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut at = 0.0;
            for [to, long, from, of] in all {
                assert_eq!(to, at, "{len} of {have}");
                assert!(from >= 0.0 && from + of <= have);
                assert!(long == of || len > have, "{len} of {have}");
                at += long;
            }
            assert_eq!(at, len);
        }
    }
}
