// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons for fingers over the land ([`wusel_players::fingers`]), like those in the game's
//! windows: grey ones with its pictures, and in the first game's interface like those of its panel.

use crate::{
    geom::{Rect, rect},
    item::{self, Face, Item, Kind, Show, State, Touch},
    look::{Font, Look, Part, Pic},
    paint::{Align, Painter, YELLOW, ink},
};
use wusel_formats_s2::{
    Image,
    content::io::{self, ButtonColor},
};
use wusel_players::fingers::{Button, Metal, Symbol, drawing};

/// So wide they are at least, in the interface's own pixels: one of the game's pictures with an
/// edge around it.
pub const LEAST: i32 = 36;

/// So wide are the pictures in the hollows of the first game's buttons.
const HOLLOW: u16 = 22;

/// Gold in the first game's colours, for what we have to draw ourselves.
const GOLD: Metal = Metal { light: [0xEC, 0xEC, 0x88], middle: [0xD0, 0x98, 0x38], dark: [0x78, 0x48, 0x18], edge: [0x18, 0x0C, 0x04] };

/// What is on a button that is so wide.
fn picture(look: &Look, symbol: Symbol, wide: i32) -> Pic {
    if look.first.is_some() {
        return Pic::Symbol(symbol, HOLLOW);
    }
    let own = Pic::Symbol(symbol, (wide - 8).clamp(8, 200) as u16);
    match symbol {
        // (the hourglass of the game is cut off, beside a machine, and its magnifying glass is for
        // looking at a place)
        Symbol::Minute | Symbol::Box | Symbol::Zoom | Symbol::Chat | Symbol::Draw => own,
        Symbol::Hand => Pic::Part(Part::HandScroll),
        Symbol::Signals => Pic::io(io::TRUMPETER),
        Symbol::Look => Pic::io(io::OBSERVE),
        Symbol::Attack => Pic::io(io::ATTACK),
        Symbol::Help => Pic::io(io::SOLDIERS_STRONG),
    }
}

/// One that is our own drawing. Like the rest of the interface it has no soft edges.
pub(crate) fn image(symbol: Symbol, side: u16) -> Image {
    let mut rgba = drawing(symbol, side.into(), &GOLD);
    rgba.chunks_exact_mut(4).for_each(|p| p[3] = if p[3] < 128 { 0 } else { 255 });
    Image { width: side.into(), height: side.into(), origin_x: 0, origin_y: 0, rgba }
}

/// Where it is in the view.
pub fn area(b: &Button) -> Rect {
    let [x, y, w, h] = b.at;
    rect(x, y, w, h)
}

/// The places of the buttons count in the interface's own pixels.
pub fn draw(p: &mut Painter, b: &Button) {
    let at = area(b);
    // a small screen with many pixels: the picture would be lost on so much stone
    let k = ((at.w + 2) / LEAST).max(1);
    let own = rect(0, 0, at.w / k, at.h / k);
    let show = Show::Pic(picture(p.look, b.symbol, own.w));
    let face = if p.look.first.is_some() { Face::Round } else { Face::Raised(ButtonColor::Grey) };
    let item = Item::new(own, Kind::Button { face, show, on: b.lit });
    let mut painter = Painter::new(p.look);
    let touch = Touch { over: b.held.then_some(own.center()), down: b.held, chosen: false };
    item::draw(&mut painter, &item, &State::default(), touch);
    if !b.symbol.note().is_empty() {
        let y = own.h - p.look.height(Font::Small) - 2;
        painter.text(Font::Small, b.symbol.note(), own.w - 3, y, Align::Right, ink(YELLOW));
    }
    p.enlarged(painter.out, (at.x, at.y), k);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{demo::Demo, look::FirstTexts, options::Options, paint::Draw, ui::{Seat, Ui}};
    use std::sync::Arc;
    use wusel_players::fingers::Key;

    /// Every button has a picture on the game's own stone or wood, and says its name while a
    /// finger is on it.
    #[test]
    fn all_symbols() {
        for first in [false, true] {
            let look = Look { first: first.then(FirstTexts::default), ..Look::plain() };
            let mut ui = Ui::new(Arc::new(look), Options::vanilla(), 1200, 540, Seat::Couch);
            let game = Demo::new();
            // (the bar counts the messages)
            let letters = |all: &[Draw], but: Rect| {
                all.iter().filter(|d| matches!(d, Draw::Quad { pic: Pic::Letter { .. }, to, .. } if !but.holds(*to))).count()
            };
            let before = ui.paint(&game);
            for symbol in Symbol::ALL {
                for (wide, held) in [(LEAST, false), (80, false), (47, true)] {
                    let button = Button { key: Key::Zoom, symbol, at: [100, 20, wide, wide], held, lit: false, name: "Name".into() };
                    ui.fingers = vec![button.clone()];
                    let all = ui.paint(&game);
                    let on = |d: &&Draw| matches!(d, Draw::Quad { to, .. } if area(&button).holds(*to));
                    let new: Vec<&Draw> = all.iter().filter(on).collect();
                    let is = |f: &dyn Fn(Pic) -> bool| new.iter().any(|d| matches!(d, Draw::Quad { pic, .. } if f(*pic)));
                    assert!(is(&|p| p == picture(&ui.look, symbol, wide / ((wide + 2) / LEAST).max(1))), "{symbol:?} {wide}");
                    let ground = if first { Pic::Hollow } else { Pic::io(io::button(ButtonColor::Grey, held)) };
                    assert!(is(&|p| p == ground), "{symbol:?} {wide}");
                    assert_eq!(letters(&all, area(&button)) > letters(&before, area(&button)), held, "{symbol:?} {wide}");
                    assert!(all.len() > before.len());
                }
            }
        }
    }
}
