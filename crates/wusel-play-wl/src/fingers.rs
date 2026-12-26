// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons for fingers over the land ([`wusel_players::fingers`]): buttons like those in the
//! windows, with Widelands' own pictures.

use crate::act::Act;
use crate::art::{Image, Pen};
use crate::desk;
use crate::node::{self, BUTTON, Frame, Scroller, WHITE, button, place as lay};
use crate::seat::Place;
use wusel_players::fingers::Symbol;

/// What is on a button.
pub fn picture(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Minute => "images/wui/menus/gamespeed_increase.png",
        Symbol::Zoom => "images/wui/menus/zoom_reset.png",
        Symbol::Hand => "images/ui_basic/cursor.png",
        Symbol::Box => "images/ui_basic/fsel.png",
        // (an arrow to a place on a map)
        Symbol::Signals => "images/wui/menus/quicknav_set.png",
        Symbol::Look => "images/wui/fieldaction/menu_tab_watch.png",
        Symbol::Attack => "images/wui/messages/messages_warfare.png",
        Symbol::Help => "images/wui/buildings/prefer_heroes.png",
        Symbol::Chat => "images/wui/menus/chat.png",
        // (a winding line)
        Symbol::Draw => "images/wui/fieldaction/menu_build_way.png",
    }
}

pub fn paint(place: &Place, pen: &mut Pen) {
    for b in &place.fingers {
        let [x, y, w, h] = b.at.map(|v| v as f32);
        let f = Frame { at: [x, y], k: w / BUTTON };
        let node = button(Image::file(picture(b.symbol))).down(b.lit).act(Act::Close);
        let (_, items) = lay(node, pen.art, [0.0; 2], &mut Scroller::default());
        items.iter().for_each(|i| i.paint(pen, f, b.held, b.held));
        // (the magnifying glass says it itself)
        if b.symbol == Symbol::Minute {
            let px = 9.0 * f.k;
            let wide = pen.art.width(b.symbol.note(), px, true);
            pen.text(b.symbol.note(), [x + w - wide - 3.0 * f.k, y + h - 13.0 * f.k], px, true, WHITE, true);
        }
    }
    if let Some(b) = place.fingers.iter().find(|b| b.held) {
        let [x, y, ..] = b.at.map(|v| v as f32);
        desk::card(place, pen, node::text(&*b.name), |[wide, _]| [x - wide - 6.0 * place.k, y]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Widelands has all pictures (with its files only, see `wusel-formats-wl`), and no two buttons
    /// look the same.
    #[test]
    fn all_symbols() {
        let mut all = Symbol::ALL.map(picture).to_vec();
        if let Some(dir) = std::env::var_os("WUSEL_DATA_WL") {
            for p in &all {
                assert!(std::path::Path::new(&dir).join(p).is_file(), "{p}");
            }
        }
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), Symbol::ALL.len());
    }
}
