// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons for fingers over the land ([`wusel_players::fingers`]): the stone that the game's
//! own buttons are made of, with its pictures on it or a small drawing of ours in their orange gold.

use crate::{
    geom::{Rect, rect},
    look::{Font, Pic},
    paint::{Align, GOLD, Painter, WHITE},
};
use wusel_formats_s3::{contents::PictureRef, picture::Picture};
use wusel_players::fingers::{Button, Metal, Symbol, drawing};

/// So wide they are at least, in the interface's own pixels: the game's large buttons.
pub const LEAST: i32 = 30;

/// A button of bare stone, half as long as the panel is wide.
pub(crate) const STONE: PictureRef = PictureRef::gui(3, 335);
/// Its edge, and what is within.
const EDGE: i32 = 5;
pub(crate) const FACE: Rect = rect(7, 7, 74, 26);

/// The colours of the arrows on the game's buttons.
const METAL: Metal = Metal { light: [255, 222, 172], middle: [230, 150, 78], dark: [122, 62, 24], edge: [14, 12, 16] };

/// Where the game has a picture: the button it is on, the part of it, and what belongs to it and
/// not to the stone.
type Found = (PictureRef, Rect, fn([u8; 3]) -> bool);

fn found(symbol: Symbol) -> Option<Found> {
    Some(match symbol {
        // (the stone is blue)
        Symbol::Hand => (PictureRef::gui(3, 194), rect(5, 2, 21, 25), |[r, _, b]| r > b.saturating_add(12)),
        Symbol::Attack => (PictureRef::gui(3, 116), rect(8, 7, 25, 24), |c| c.iter().any(|v| *v > 78)),
        Symbol::Minute | Symbol::Zoom | Symbol::Box | Symbol::Signals | Symbol::Look | Symbol::Help | Symbol::Chat | Symbol::Draw => return None,
    })
}

/// A symbol in a square of this size. `file`: the game's pictures. They are as large as in the
/// panel: on a button that is much larger all symbols are ours, so that they look like one hand's.
pub(crate) fn image(symbol: Symbol, side: u16, file: impl Fn(PictureRef) -> Option<Picture>) -> Picture {
    let game = found(symbol).and_then(|(link, part, own)| cut(&file(link)?, part, own, side.into()));
    let own = || Picture { width: side.into(), height: side.into(), rgba: drawing(symbol, side.into(), &METAL), ..Picture::default() };
    game.unwrap_or_else(own)
}

/// Takes a thing off its button, with a dark line around it; nothing where it would be lost.
fn cut(p: &Picture, part: Rect, own: fn([u8; 3]) -> bool, side: u32) -> Option<Picture> {
    let (w, h) = (part.w + 2, part.h + 2);
    if side as i32 * 2 > w.max(h) * 3 {
        return None;
    }
    let color = |x: i32, y: i32| {
        let within = part.moved(-part.x, -part.y).contains(x, y);
        let c = p.pixel(u32::try_from(part.x + x).ok()?, u32::try_from(part.y + y).ok()?).filter(|_| within)?;
        own([c[0], c[1], c[2]]).then_some([c[0], c[1], c[2], 255])
    };
    if p.width < part.right() as u32 || p.height < part.bottom() as u32 {
        return None;
    }
    let mut rgba = vec![0; (side * side * 4) as usize];
    let (left, top) = ((side as i32 - w) / 2, (side as i32 - h) / 2);
    for (x, y) in (0..side as i32).flat_map(|y| (0..side as i32).map(move |x| (x, y))) {
        let (px, py) = (x - left - 1, y - top - 1);
        let beside = || [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dy)| color(px + dx, py + dy).is_some());
        let c = color(px, py).or_else(|| beside().then_some([10, 8, 12, 220]));
        let at = ((y * side as i32 + x) * 4) as usize;
        rgba[at..at + 4].copy_from_slice(&c.unwrap_or([0; 4]));
    }
    Some(Picture { width: side, height: side, rgba, ..Picture::default() })
}

/// Where it is in the view.
pub fn area(b: &Button) -> Rect {
    let [x, y, w, h] = b.at;
    rect(x, y, w, h)
}

/// The places of the buttons count in the interface's own pixels.
pub fn draw(p: &mut Painter, b: &Button) {
    let at = area(b);
    let shade = if b.held { [170, 170, 170, 255] } else { [255; 4] };
    let by = i32::from(b.held);
    p.tiled(Pic::Slab, at.inset(EDGE), shade);
    p.edges(Pic::File(STONE), at, EDGE, shade);
    if b.lit {
        p.frame(at.inset(EDGE - 1), 2, GOLD);
    }
    let side = ((at.w - 2 * EDGE) * 4 / 5).clamp(8, 200) as u16;
    p.centered(Pic::Symbol(b.symbol, side), at.moved(by, by), shade);
    if !b.symbol.note().is_empty() {
        let line = p.look.height(Font::Small, p.size);
        p.text(Font::Small, b.symbol.note(), at.right() - EDGE + by, at.bottom() - EDGE - line + by, Align::Right, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, Seat, Ui, demo::Demo, look::Look, paint::Draw};
    use std::sync::Arc;
    use wusel_formats_s3::contents::People;
    use wusel_players::fingers::Key;

    /// Every button has a picture on the game's own stone, and says its name while a finger is on
    /// it.
    #[test]
    fn all_symbols() {
        for (w, h, seat) in [(1200, 540, Seat::Couch), (1280, 960, Seat::Desk)] {
            let mut ui = Ui::new(Arc::new(Look::plain()), Options::vanilla(), w, h, seat);
            let game = Demo::new(People::Roman, 4);
            for symbol in Symbol::ALL {
                for (wide, held) in [(LEAST, false), (80, false), (47, true)] {
                    let button = Button { key: Key::Zoom, symbol, at: [300, 20, wide, wide], held, lit: false, name: "Name".into() };
                    ui.fingers = vec![button.clone()];
                    let all = ui.paint(&game);
                    let new: Vec<Pic> = all
                        .iter()
                        .filter_map(|d| match d {
                            Draw::Quad { pic, to, .. } if area(&button).moved(1, 1).overlaps(*to) => Some(*pic),
                            _ => None,
                        })
                        .collect();
                    assert!(new.iter().any(|p| matches!(p, Pic::Symbol(s, _) if *s == symbol)), "{symbol:?} {wide}");
                    assert!(new.contains(&Pic::Slab) && new.contains(&Pic::File(STONE)), "{symbol:?} {wide}");
                    let written: String = all.iter().filter_map(|d| if let Draw::Letter { letter, color, .. } = d { (*color == WHITE).then_some(*letter) } else { None }).collect();
                    assert_eq!(written.contains("Name"), held, "{symbol:?}: {written}");
                }
            }
        }
    }

    /// The thing without its button.
    #[test]
    fn off_the_button() {
        let pixel = |n: u32| if n % 30 == 9 { [200, 120, 40, 255] } else { [60, 70, 100, 255] };
        let p = Picture { width: 30, height: 30, rgba: (0..900).flat_map(pixel).collect(), ..Picture::default() };
        for side in [27, 36] {
            let made = image(Symbol::Hand, side, |_| Some(p.clone()));
            let row: Vec<[u8; 4]> = (0..u32::from(side)).filter_map(|x| made.pixel(x, u32::from(side) / 2)).collect();
            assert_eq!(row.iter().filter(|c| **c == [200, 120, 40, 255]).count(), 1);
            assert_eq!(row.iter().filter(|c| c[3] == 220).count(), 2);
            assert_eq!(row.iter().filter(|c| c[3] == 0).count(), usize::from(side) - 3);
        }
        // (without the game's files, and where it would be lost)
        let own = image(Symbol::Hand, 54, |_| None);
        assert!(own.rgba.chunks(4).any(|c| c[3] == 255));
        assert_eq!(image(Symbol::Hand, 54, |_| Some(p.clone())).rgba, own.rgba);
    }
}
