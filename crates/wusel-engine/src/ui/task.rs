// SPDX-License-Identifier: GPL-3.0-or-later

//! The page with the task of a match has room for some lines. Of a longer text it shows one leaf
//! after the other, as the pages with players do (`leaves.rs`): two buttons and the wheel.

use super::leaves::inside;
use super::{TextRenderer, Ui};
use crate::painter::{own_control, wrap};
use wusel_formats::guidat::{Container, Control, GuiDat};

const PAGE: usize = 35;
/// The kind of control that has the text.
const TEXT: u8 = 21;

/// Controls that the game's files do not have: back, which leaf it is, and on.
const BACK: u16 = 60_011;
const WHICH: u16 = 60_012;
const NEXT: u16 = 60_013;
/// From where they are, how wide, and how high all are.
const BUTTONS: [(u16, u16, u16); 3] = [(WHICH, 54, 102), (BACK, 36, 48), (NEXT, 158, 40)];
pub(super) const HEIGHT: u16 = 16;
/// Below the text and the line that ends it, where the page is the game's own.
const TOP: u16 = 322;

/// Adds them to the page. They are hidden while the whole text has room.
pub(super) fn add(dat: &mut GuiDat) {
    let Some(c) = dat.containers.get_mut(PAGE).and_then(Option::as_mut) else { return };
    for (id, [x, y, width, height]) in buttons(TOP) {
        let (kind, pictures) = match id {
            BACK => (17, (516, 517)),
            NEXT => (17, (518, 519)),
            _ => (4, (0, 0)),
        };
        c.controls.push(own_control(id, [x, y, width, height], kind, pictures));
    }
}

/// Where they are, so far down on the page.
pub(super) fn buttons(y: u16) -> [(u16, [u16; 4]); 3] {
    BUTTONS.map(|(id, x, width)| (id, [x, y, width, HEIGHT]))
}

/// Which leaf of the text is shown, and how many there are.
#[derive(Default)]
pub(crate) struct Leaf {
    at: usize,
    of: usize,
}

impl Leaf {
    fn turn(&mut self, next: bool) {
        self.at = if next { (self.at + 1).min(self.of.saturating_sub(1)) } else { self.at.saturating_sub(1) };
    }
}

impl Ui {
    /// The lines of the task, as the page has them.
    pub(super) fn task_lines(&mut self, font: u8, width: f32) -> Vec<String> {
        let (script, letters) = (&self.script, &mut self.text);
        let said = script.briefing.as_ref().map(|b| b.1.trim());
        let to_win = script.to_win.as_deref().filter(|_| crate::flat::is_ours());
        let body = said.into_iter().chain(to_win).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
        if body.is_empty() { Vec::new() } else { wrap(&body, width, |s| letters.line_width(s, font)) }
    }

    /// Once per frame, when everything has its place: as much of the task as its box has room for.
    pub(super) fn cut_task(&mut self) {
        self.script.leaf.of = 0;
        if !self.is_open(PAGE) {
            return;
        }
        let Some(k) = self.page(PAGE).and_then(|c| c.controls.iter().find(|k| k.kind == TEXT)).cloned() else { return };
        // (the letters are so far from the sides of a control)
        let lines = self.task_lines(k.font, f32::from(k.width) - 4.0);
        let rows = ((f32::from(k.height) / TextRenderer::line_height(k.font) + 0.01) as usize).max(1);
        let leaf = &mut self.script.leaf;
        leaf.of = lines.len().div_ceil(rows);
        leaf.at = leaf.at.min(leaf.of.saturating_sub(1));
        let (at, of) = (leaf.at, leaf.of);
        let shown: Vec<&str> = lines.iter().skip(at * rows).take(rows).map(String::as_str).collect();
        self.set_text(PAGE, k.id, shown.join("\n"));
        self.set_text(PAGE, WHICH, format!("{} / {of}", at + 1));
        self.set_hidden(PAGE, WHICH, of < 2);
        for (id, end, tip) in [(BACK, at == 0, tr!("task-back")), (NEXT, at + 1 >= of, tr!("task-next"))] {
            if let Some(k) = self.ctl(PAGE, id) {
                k.hidden = of < 2;
                k.disabled = end;
                k.pressed &= !end;
                k.tip = Some(tip);
            }
        }
    }

    /// The button `id`, if it is one of these.
    pub(super) fn task_action(&mut self, id: u16) -> bool {
        if !matches!(id, BACK | NEXT) {
            return false;
        }
        self.script.leaf.turn(id == NEXT);
        true
    }

    /// The wheel over the task turns to its other leaves; false if it has none or is not there.
    pub(super) fn task_wheel(&mut self, at: (f32, f32), up: bool, steps: u32) -> bool {
        let over = |k: &Control, c: &Container| inside(c, [0, k.y, 208, k.height + HEIGHT + 20], at);
        let there = self.is_open(PAGE) && self.script.leaf.of > 1;
        if !there || !self.page(PAGE).is_some_and(|c| c.controls.iter().any(|k| k.kind == TEXT && over(k, c))) {
            return false;
        }
        (0..steps).for_each(|_| self.script.leaf.turn(!up));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_game::game::Game;

    /// Every line of a long text comes once, and none below the box: on the game's page and on ours
    /// (with the installed game only).
    #[test]
    fn a_long_task_stays_in_its_box() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let Some(map) = std::fs::read_dir(dir.join("Map/Multiplayer")).into_iter().flatten().flatten().find_map(|e| wusel_formats::map::MapFile::open(&e.path()).ok()) else { return };
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let g = Game::from_map(&map, rules).unwrap();
        for ours in [false, true] {
            crate::ui::modern::TRIED.set(ours);
            crate::options::EVERY.set(Some(i32::from(ours)));
            for lines in [1, 12, 100] {
                let mut ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
                ui.screen = (1280, 1024);
                let all: Vec<String> = (1..=lines).map(|n| format!("Line {n}.")).collect();
                ui.script.briefing = Some((String::new(), all.join("\n")));
                ui.open_tab(5, 1);
                let update = |ui: &mut Ui| (0..2).for_each(|_| _ = ui.update(&g, 1, &crate::audio::Settings::default()));
                update(&mut ui);
                let mut read = Vec::new();
                loop {
                    let c = ui.page(PAGE).unwrap();
                    let k = c.controls.iter().find(|k| k.kind == TEXT).unwrap();
                    let (high, middle) = (f32::from(k.height), (f32::from(c.x + k.x + 90), f32::from(c.y + k.y + 20)));
                    let text = ui.ctl_ref(PAGE, k.id).unwrap().text.clone().unwrap();
                    let now: Vec<String> = text.split('\n').map(str::to_owned).collect();
                    assert!(now.len() as f32 * TextRenderer::line_height(k.font) <= high, "ours {ours}, {lines} lines");
                    for b in c.controls.iter().filter(|b| ui.script.leaf.of > 1 && matches!(b.id, BACK | NEXT)) {
                        assert!(b.y >= k.y + k.height && b.y + b.height <= 341, "ours {ours}: {} at {}", b.id, b.y);
                    }
                    read.extend(now);
                    if ui.script.leaf.at + 1 >= ui.script.leaf.of {
                        break;
                    }
                    assert!(ui.wheel(middle, false, 1));
                    update(&mut ui);
                }
                assert_eq!(read, all, "ours {ours}");
                assert_eq!(ui.script.leaf.of > 1, lines == 100, "ours {ours}, {lines} lines");
            }
        }
        crate::ui::modern::TRIED.set(false);
        crate::options::EVERY.set(None);
    }
}
