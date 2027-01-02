// SPDX-License-Identifier: GPL-3.0-or-later

//! With fewer pages in the side panel (option `modern_panel`) the second view of the map is a window
//! over the land at its lower right, and only when somebody wants it: the eye at a message opens it
//! with the place that the message is about, while the main view stays where it is. Its cross closes
//! it. The page of the interface can keep it open, or put it below the panel as the original has it.

use super::below::Part;
use super::edges::WIDTH;
use super::plate::Look;
use super::signs::Sign;
use super::{Extra, Local, Ui, tables};
use wusel_formats::guidat::{Container, Control};
use wusel_game::grid::Pos;

type Rect = [f32; 4];

/// How wide it is at least and at most.
const WIDE: std::ops::RangeInclusive<f32> = 210.0..=320.0;
/// So much of the land beside the panel it may take.
const PART: f32 = 0.3;
/// What is around the picture on both sides, and above and below it.
pub(super) const AROUND: [f32; 2] = [36.0, 66.0];
/// How high the picture is for its width.
const SHAPE: f32 = 0.7;

fn meet(a: Rect, b: Rect) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// As far down and then as far to the right as it can be without lying on anything. Smaller if it has
/// no room; `None`: not even then.
fn place([wide, high]: [f32; 2], left: f32, taken: &[Rect]) -> Option<Rect> {
    let best = ((wide - left) * PART).clamp(*WIDE.start(), *WIDE.end()).round();
    let mut bottoms: Vec<f32> = taken.iter().map(|t| t[1]).chain([high]).collect();
    let mut rights: Vec<f32> = taken.iter().map(|t| t[0]).chain([wide]).collect();
    for all in [&mut bottoms, &mut rights] {
        all.sort_by(|a, b| b.total_cmp(a));
    }
    [best, *WIDE.start()].into_iter().find_map(|w| {
        let h = ((w - AROUND[0]) * SHAPE + AROUND[1]).round();
        let mut places = bottoms.iter().flat_map(|bottom| rights.iter().map(move |right| [(right - w).floor(), (bottom - h).floor(), w, h]));
        places.find(|r| r[0] >= left && r[1] >= 0.0 && r[0] + w <= wide && r[1] + h <= high && !taken.iter().any(|t| meet(*r, *t)))
    })
}

impl Ui {
    /// Once per frame: which magnifier of the second view a match begins with (option `view_farther`:
    /// the one that shows most). A lesson speaks of the original's.
    pub(super) fn settle_view(&mut self) {
        let on = crate::options::on("view_farther") && !self.script.tutorial_game && (self.has_boxes() || super::army::is_modern());
        if !std::mem::replace(&mut self.window.begun, true) && on {
            self.window.zoom = tables::WINDOW_ZOOMS[0].1;
        }
    }

    /// Where the window over the land is, if it is open.
    pub(super) fn view_in_land(&self) -> Option<Rect> {
        self.modern.below.in_land
    }

    /// Once per frame: is it there, and where. Not over the messages or the buttons for fingers.
    pub(super) fn arrange_view(&mut self) {
        self.modern.below.in_land = None;
        if self.below_at(Part::View).is_some() {
            // (one is enough)
            self.modern.below.looks = false;
        }
        if !self.modern.below.corner && !self.modern.below.looks || self.below_at(Part::View).is_some() {
            return;
        }
        let mut taken: Vec<Rect> = self.news.area().into_iter().collect();
        taken.extend(self.fingers.iter().map(|b| b.at).chain(self.help_at).map(|at| at.map(|v| v as f32)));
        let screen = [self.screen.0 as f32, self.screen.1 as f32];
        let Some(r) = place(screen, WIDTH, &taken) else { return };
        let Some(own) = self.container(tables::WINDOW) else { return };
        let [x, y, w, h] = r.map(|v| v as u16);
        // (the magnifiers stay on the left, and the cross takes the place of the crosshair)
        let moved = |k: &Control| Control { x: if k.id == tables::CROSSHAIR { w - 84 } else { k.x }, ..k.clone() };
        let page = Container { x, y, width: w, height: h, background: 0, controls: own.controls.iter().map(moved).collect(), index: own.index, slot: own.slot, flags: own.flags };
        self.lay_as_it_is(tables::WINDOW, page);
        self.modern.below.in_land = Some(r);
        let cross = [r[0] + r[2] - 48.0, r[1] + 14.0, 30.0, 30.0];
        self.extras.push(Extra { look: Look::Sign(Sign::Cross), tip: Some(tr!("ui-view-close")), ..Extra::local(cross, "", Local::CloseView) });
    }

    /// It is open or not, until somebody says something else.
    pub(super) fn keep_view(&mut self, open: bool) {
        let kept = self.modern.below.corner;
        (self.modern.below.corner, self.modern.below.looks) = (open, false);
        if !open && !kept {
            return;
        }
        let mut lines = self.modern.below.lines().to_vec();
        for l in lines.iter_mut().filter(|l| open && l.part == Part::View) {
            l.on = false;
        }
        self.keep_below(lines);
    }

    /// The second view shows this place, and opens for it.
    pub(super) fn look_at(&mut self, at: Pos) {
        (self.window.wish, self.window.choosing) = (Some(at), false);
        self.modern.below.looks = true;
    }

    /// A click into the picture: the main view goes there.
    pub(super) fn view_click(&mut self, x: f32, y: f32) -> bool {
        let inside = |r: [u32; 4]| {
            let [l, t, w, h] = r.map(|v| v as f32);
            x >= l && y >= t && x < l + w && y < t + h
        };
        let hit = self.view_in_land().is_some() && self.window_rect().is_some_and(inside);
        self.window.jump |= hit;
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// At the lower right, on nothing else, and never beyond the land.
    #[test]
    fn the_window_lies_on_nothing() {
        let screens = [[1920.0, 1080.0], [1280.0, 800.0], [1280.0, 720.0], [960.0, 540.0], [640.0, 1280.0], [540.0, 960.0]];
        for [w, h] in screens {
            let bar = [210.0, h - 58.0, w - 210.0, 58.0];
            let folded = [210.0, h - 58.0, 200.0, 58.0];
            let buttons = [[w - 60.0, h - 160.0, 52.0, 52.0], [w - 60.0, h - 220.0, 52.0, 52.0]];
            for taken in [vec![], vec![bar], vec![folded], vec![bar, buttons[0], buttons[1]]] {
                let r = place([w, h], 210.0, &taken).unwrap_or_else(|| panic!("no room on {w}x{h} beside {taken:?}"));
                assert!(r[0] >= 210.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{w}x{h}: {r:?}");
                assert!(taken.iter().all(|t| !meet(r, *t)), "{w}x{h}: {r:?} on {taken:?}");
                assert!(WIDE.contains(&r[2]), "{r:?}");
                if taken.is_empty() {
                    assert_eq!([r[0] + r[2], r[1] + r[3]], [w, h]);
                }
            }
        }
        assert_eq!(place([400.0, 300.0], 210.0, &[]), None);
    }

    /// With the installed game: the second view has the game's own three magnifiers and its crosshair, and
    /// a match begins with the one that shows most, in the original with the second. Whatever is chosen
    /// then stays.
    #[test]
    fn three_steps_and_the_widest_first() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            for (every, first) in [(0, 1), (3, 0)] {
                crate::options::EVERY.set(Some(every));
                let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
                ui.settle_view();
                assert_eq!(ui.window.zoom, tables::WINDOW_ZOOMS[first].1, "tribe {tribe}, options {every}");
                // (one of the Trojans' is a button that repeats)
                let all: Vec<Control> = ui.container(tables::WINDOW).unwrap().controls.iter().filter(|k| matches!(k.kind, 0 | 17)).cloned().collect();
                let mut ids: Vec<u16> = all.iter().map(|k| k.id).collect();
                ids.sort_unstable();
                assert_eq!(ids, [tables::CROSSHAIR, tables::WINDOW_ZOOMS[0].0, tables::WINDOW_ZOOMS[1].0, tables::WINDOW_ZOOMS[2].0], "tribe {tribe}");
                for (id, zoom) in tables::WINDOW_ZOOMS {
                    let button = all.iter().find(|k| k.id == id).unwrap();
                    ui.action(tables::WINDOW, button);
                    ui.settle_view();
                    assert_eq!(ui.window.zoom, zoom, "tribe {tribe}, options {every}");
                }
                crate::options::EVERY.set(None);
            }
        }
    }
}
