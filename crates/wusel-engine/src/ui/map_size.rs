//! The option `panel_map`: the panel's own small map is larger, with the frame and the buttons
//! around it, and all that is below it in the panel moves down.

use super::Ui;
use crate::minimap::{PHONE, SMALL, Shape};
use wusel_formats::guidat::Container;

/// Surfaces of the panel that lie below the small map, those beside them, and the sign at the
/// lower end.
const BELOW: [u16; 6] = [2, 3, 4, 5, 6, 8];
/// Where the pages end that are always there (the overview and the second view have the room that
/// is left).
const PAGES_END: u32 = 600;

/// How large the small map is, in halves of the original's size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Halves(u16);

impl Default for Halves {
    fn default() -> Self {
        Self(2)
    }
}

impl Halves {
    fn of(self, v: u16) -> u16 {
        (u32::from(v) * u32::from(self.0) / 2) as u16
    }

    /// How much further down the rest of the panel is.
    fn more(self) -> u16 {
        self.of(SMALL.h as u16) - SMALL.h as u16
    }

    /// The largest up to the wanted one that a view of this height has room for.
    fn fitting(wanted: i32, high: u32) -> Self {
        let wanted = 2 + wanted.clamp(0, 2) as u16;
        (2..=wanted).rev().map(Self).find(|s| PAGES_END + u32::from(s.more()) <= high).unwrap_or_default()
    }

    /// The same page in this size.
    fn page(self, original: &Container) -> Container {
        let mut page = original.clone();
        (page.width, page.height) = (self.of(page.width), self.of(page.height));
        for k in &mut page.controls {
            [k.x, k.y, k.width, k.height] = [k.x, k.y, k.width, k.height].map(|v| self.of(v));
        }
        page
    }
}

#[derive(Default)]
pub(super) struct MapSize {
    size: Halves,
    /// The page with the small map as it was.
    original: Option<Container>,
}

impl Ui {
    /// How many times as large as the original's the small map is, with what stands around it.
    pub(super) fn map_times(&self) -> f32 {
        f32::from(self.map_size.size.0) / 2.0
    }

    /// Where something of the original's panel is that is so far down.
    pub(super) fn below_the_map(&self, y: f32) -> f32 {
        if y < 210.0 { y } else { y + f32::from(self.map_size.size.more()) }
    }

    /// The small map in the panel.
    pub fn map_shape(&self) -> Shape {
        if self.on_phone { PHONE } else { Shape::panel(self.map_size.size.0.into()) }
    }

    /// Where the land begins beside the panel, and from where on nothing of the panel is at the upper edge any more: the
    /// small map with its buttons is wider than what stands below it.
    pub(crate) fn beside_map(&self) -> [f32; 2] {
        if self.on_phone {
            return [0.0; 2];
        }
        [super::PANEL_WIDTH, (self.map_shape().w as f32).max(super::PANEL_WIDTH)]
    }

    /// Before each picture: the small map has the size that is wanted, if there is room for it.
    pub(super) fn fit_map(&mut self) {
        self.resize_map(Halves::fitting(crate::options::value("panel_map"), self.screen.1));
    }

    fn resize_map(&mut self, size: Halves) {
        if size == self.map_size.size {
            return;
        }
        let Some(Some(page)) = self.dat.containers.first_mut() else { return };
        let original = self.map_size.original.get_or_insert_with(|| page.clone());
        *page = size.page(original);
        let (was, is) = (self.map_size.size.more(), size.more());
        for c in self.dat.containers.iter_mut().flatten().filter(|c| BELOW.contains(&c.slot)) {
            c.y = (c.y + is).saturating_sub(was);
        }
        self.map_size.size = size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_large_as_there_is_room_for() {
        for (wanted, high, halves) in [(0, 1080, 2), (1, 600, 2), (1, 704, 2), (1, 705, 3), (2, 720, 3), (2, 809, 3), (2, 810, 4), (2, 1080, 4), (9, 2160, 4)] {
            assert_eq!(Halves::fitting(wanted, high), Halves(halves), "{wanted} in {high}");
        }
    }

    /// All of the panel stays together in every size, and is as it was in the end (with the
    /// installed game only).
    #[test]
    fn the_panel_moves_along() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            let places = |ui: &Ui| -> Vec<_> {
                let all = ui.dat.containers.iter().flatten();
                all.map(|c| (c.slot, [c.x, c.y, c.width, c.height], c.controls.iter().map(|k| [k.x, k.y, k.width, k.height]).collect::<Vec<_>>())).collect()
            };
            let before = places(&ui);
            for halves in [3, 4, 3, 2] {
                ui.resize_map(Halves(halves));
                let map = ui.container(0).unwrap().clone();
                assert_eq!((u32::from(map.width), u32::from(map.height)), (ui.map_shape().w, ui.map_shape().h));
                assert_eq!(f32::from(map.height), 210.0 * ui.map_times());
                for (now, was) in places(&ui).iter().zip(&before).filter(|(now, _)| now.0 != 0) {
                    let more = if BELOW.contains(&now.0) { map.height - 210 } else { 0 };
                    assert_eq!(now.1, [was.1[0], was.1[1] + more, was.1[2], was.1[3]], "tribe {tribe}, {halves} halves");
                    assert_eq!(now.2, was.2);
                }
                for k in &map.controls {
                    assert!(k.x + k.width <= map.width && k.y + k.height <= map.height, "tribe {tribe}, {halves} halves: {}", k.id);
                }
            }
            assert_eq!(places(&ui), before, "tribe {tribe}");
        }
    }
}
