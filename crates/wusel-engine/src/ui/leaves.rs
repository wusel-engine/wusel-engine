// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages that list players have rows for eight of them. In a match with more, a line below the
//! rows turns to the others: two buttons, which go on while they are held, and the wheel.

use super::Ui;
use crate::painter::own_control;
use wusel_formats::guidat::{Container, GuiDat};

/// Rows of a page.
pub(super) const ROWS: usize = 8;

/// Controls that the game's files do not have.
const WHICH: u16 = 60_001;
pub(super) const FIRST: u16 = WHICH;
const BACK: u16 = 60_002;
const NEXT: u16 = 60_003;

/// Where a page has the line: the button back, "9-16 / 40" and the button on, each from x and as
/// wide as this. The pictures of the buttons are at their left end.
struct Line {
    page: usize,
    y: u16,
    back: (u16, u16),
    which: (u16, u16),
    next: (u16, u16),
}

const LINES: [Line; 3] = [
    Line { page: 28, y: 325, back: (124, 64), which: (142, 116), next: (260, 64) },
    Line { page: 75, y: 325, back: (124, 64), which: (142, 116), next: (260, 64) },
    Line { page: 58, y: 303, back: (36, 48), which: (54, 102), next: (158, 40) },
];
const HEIGHT: u16 = 16;

/// The rows of the statistics from above to below, closer together to have room for the line.
const TOP: u16 = 256;
const STEP: u16 = 17;

/// Adds the line to the pages. It is hidden until there are more players than rows.
pub(super) fn add(dat: &mut GuiDat) {
    for line in &LINES {
        let Some(c) = dat.containers.get_mut(line.page).and_then(Option::as_mut) else { continue };
        let control = |id, (x, width): (u16, u16), kind, pictures| own_control(id, [x, line.y, width, HEIGHT], kind, pictures);
        // (the buttons come last: they are over the text)
        c.controls.push(control(WHICH, line.which, 4, (0, 0)));
        c.controls.push(control(BACK, line.back, 17, (516, 517)));
        c.controls.push(control(NEXT, line.next, 17, (518, 519)));
    }
}

/// Which way a control turns the pages.
fn way(id: u16) -> Option<bool> {
    match id {
        BACK => Some(false),
        NEXT => Some(true),
        _ => None,
    }
}

impl Ui {
    /// The first player (from 0) of the eight that a page has rows for, of `n` in the match.
    /// `rows` are the first controls of its columns if the rows have to make room for the line.
    pub(super) fn leaf(&mut self, c: usize, n: usize, rows: &[u16]) -> usize {
        self.players = n;
        let leaves = self.leaves();
        self.sel.leaf = self.sel.leaf.min(leaves - 1);
        let first = self.sel.leaf * ROWS;
        for id in [WHICH, BACK, NEXT] {
            self.set_hidden(c, id, leaves == 1);
        }
        if leaves == 1 {
            return first;
        }
        if let Some(c) = self.dat.containers.get_mut(c).and_then(Option::as_mut) {
            closer(c, rows);
        }
        self.set_text(c, WHICH, format!("{}-{} / {n}", first + 1, (first + ROWS).min(n)));
        for (id, end, tip) in [(BACK, first == 0, tr!("players-back")), (NEXT, first + ROWS >= n, tr!("players-next"))] {
            if let Some(k) = self.ctl(c, id) {
                k.disabled = end;
                k.pressed &= !end;
                k.tip = Some(tip);
            }
        }
        first
    }

    fn leaves(&self) -> usize {
        self.players.div_ceil(ROWS).max(1)
    }

    /// There are more players than a page has rows.
    pub(super) fn many_players(&self) -> bool {
        self.leaves() > 1
    }

    /// A page that opens shows the player who looks at it.
    pub(super) fn first_leaf(&mut self) {
        let own = usize::from(self.player.saturating_sub(1));
        self.sel.leaf = self.seated.iter().position(|at| *at == own).unwrap_or(own) / ROWS;
    }

    /// Whether the page that is open lists players and has more than fit.
    fn leafed(&self) -> Option<&'static Line> {
        LINES.iter().find(|l| self.is_open(l.page) && self.awake(l.page)).filter(|_| self.leaves() > 1)
    }

    /// Turns to the next eight players or those before; false if there are none.
    pub fn turn_leaf(&mut self, next: bool) -> bool {
        if self.leafed().is_none() {
            return false;
        }
        let to = if next { self.sel.leaf + 1 } else { self.sel.leaf.wrapping_sub(1) };
        let there = to < self.leaves();
        if there {
            self.sel.leaf = to;
        }
        there
    }

    /// The button `id` of the line, if it is one.
    pub(super) fn leaf_action(&mut self, id: u16) -> bool {
        let Some(next) = way(id) else { return false };
        self.turn_leaf(next);
        true
    }

    /// The wheel over a page: over the chart of the statistics it makes the curves higher or
    /// lower as their two buttons do, over the players it turns to the others, over pictures of
    /// chosen units it takes some out and in again, `steps` times. A long task has leaves, too.
    /// False if it does nothing there (see [`Self::wheel_is_for_land`]).
    pub fn wheel(&mut self, (x, y): (f32, f32), up: bool, steps: u32) -> bool {
        if self.news_wheel((x, y), up, steps) || self.wheel_units((x, y), up, steps) || self.task_wheel((x, y), up, steps) {
            return true;
        }
        for page in [28, 75, 76] {
            let Some(c) = self.page(page).filter(|_| self.is_open(page)) else { continue };
            let chart = c.controls.iter().find(|k| k.kind == 9);
            if chart.is_some_and(|k| inside(c, [k.x, k.y, k.width, k.height], (x, y))) {
                (0..steps).for_each(|_| self.zoom_statistics(up));
                return true;
            }
        }
        let Some(line) = self.leafed() else { return false };
        let Some(c) = self.page(line.page) else { return false };
        // from the first row down to the line
        let rows = c.controls.iter().filter(|k| k.kind == 3).map(|k| k.y).min().unwrap_or(line.y);
        if !inside(c, [0, rows, c.width, c.height.saturating_sub(rows)], (x, y)) {
            return false;
        }
        (0..steps).for_each(|_| _ = self.turn_leaf(!up));
        true
    }

    /// Whether the wheel at a point brings the land nearer: over the land, the small map and the
    /// picture of its second view, as in the original, but not over the rest of the interface.
    pub fn wheel_is_for_land(&self, (x, y): (f32, f32)) -> bool {
        let small = || self.map_shape().cell_at((1, 1), x, y).is_some();
        let second = || self.window_rect().is_some_and(|r| within(r.map(|v| v as f32), (x, y)));
        !self.covers(x, y) || !self.overlay_hit(x, y) && (small() || second())
    }
}

fn within([x, y, w, h]: [f32; 4], at: (f32, f32)) -> bool {
    at.0 >= x && at.1 >= y && at.0 < x + w && at.1 < y + h
}

pub(super) fn inside(c: &Container, [x, y, w, h]: [u16; 4], at: (f32, f32)) -> bool {
    within([f32::from(c.x) + f32::from(x), f32::from(c.y) + f32::from(y), w.into(), h.into()], at)
}

/// The rows are in two columns of four.
fn closer(c: &mut Container, rows: &[u16]) {
    for k in &mut c.controls {
        if let Some(i) = rows.iter().find_map(|r| k.id.checked_sub(*r).filter(|i| *i < ROWS as u16)) {
            k.y = TOP + STEP * (i % 4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tables;
    use wusel_formats::guidat::Control;
    use wusel_game::grid::Pos;

    /// The part of a page that its picture covers.
    const FRAME: u16 = 341;

    /// Over the panel the wheel leaves the land alone, but not over the two pictures of it (with
    /// the installed game only).
    #[test]
    fn the_wheel_over_the_panel() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.screen = (1280, 1024);
        for c in [0, 7, 38, tables::OVERVIEW, tables::WINDOW] {
            ui.open_container(c);
        }
        let middle = |c: &Container, k: &Control| (f32::from(c.x + k.x + k.width / 2), f32::from(c.y + k.y + k.height / 2));
        for (c, id) in [(0, 614), (7, 1021), (tables::WINDOW, tables::WINDOW_ZOOMS[0].0)] {
            let c = ui.container(c).unwrap();
            let k = c.controls.iter().find(|k| k.id == id).unwrap();
            assert!(!ui.wheel_is_for_land(middle(c, k)), "button {id}");
        }
        for c in [38, tables::OVERVIEW] {
            let c = ui.container(c).unwrap();
            for y in (c.y..c.y + c.height).step_by(20) {
                assert!(!ui.wheel_is_for_land((60.0, y.into())), "{y}");
            }
        }
        let [x, y] = ui.map_shape().spot((100, 100), Pos::new(50, 50));
        assert!(ui.covers(x, y) && ui.wheel_is_for_land((x, y)), "the small map");
        let (x, y) = (tables::WINDOW_RECT[0] as f32 + 80.0, ui.window_rect().unwrap()[1] as f32 + 80.0);
        assert!(ui.covers(x, y) && ui.wheel_is_for_land((x, y)), "the second view");
        assert!(!ui.covers(700.0, 500.0) && ui.wheel_is_for_land((700.0, 500.0)), "the land");
    }

    /// Everybody can be reached with any number of players: the buttons are in the panel, take the
    /// click and are not in the way of a row (with the installed game only).
    #[test]
    fn all_players_can_be_reached() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in [0, 1, 2, 4] {
            for n in [2, 8, 9, 12, 40, 250] {
                for line in &LINES {
                    let rows = Ui::stat_rows(line.page);
                    let rows = rows.as_ref().map_or(&[][..], |r| &r[..]);
                    let mut ui = Ui::new(&dir, tribe, rules.names()).unwrap();
                    ui.open_container(line.page);
                    let at = |ui: &Ui, id: u16| {
                        let c = ui.container(line.page).unwrap();
                        let k = c.controls.iter().find(|k| k.id == id).unwrap();
                        assert!(k.y + k.height <= FRAME && k.x + k.width <= c.width, "{id} on page {} of tribe {tribe}", line.page);
                        // a corner that is far from the picture
                        (f32::from(c.x + k.x + k.width) - 1.0, f32::from(c.y + k.y + k.height) - 1.0)
                    };
                    let mut seen = vec![ui.leaf(line.page, n, rows)];
                    let (x, y) = at(&ui, NEXT);
                    if n <= ROWS {
                        assert!(ui.control_at(x, y).is_none_or(|(_, k)| way(k.id).is_none()));
                        assert!(!ui.wheel((x, y), false, 1) && !ui.turn_leaf(true));
                        continue;
                    }
                    for k in &ui.container(line.page).unwrap().controls {
                        let row = rows.iter().any(|r| (*r..*r + 8).contains(&k.id)) && k.kind == 3;
                        assert!(!row || k.y + k.height <= line.y, "{} is under the line", k.id);
                    }
                    loop {
                        assert!(ui.covers(x, y), "the click goes to the map");
                        ui.click(x, y);
                        ui.mouse_up(x, y);
                        let first = ui.leaf(line.page, n, rows);
                        if seen.last() == Some(&first) {
                            break;
                        }
                        seen.push(first);
                    }
                    assert_eq!(seen, (0..n).step_by(ROWS).collect::<Vec<_>>(), "page {} of {n}", line.page);
                    let (x, y) = at(&ui, BACK);
                    ui.click(x, y);
                    ui.mouse_up(x, y);
                    assert_eq!(ui.leaf(line.page, n, rows), seen[seen.len() - 2]);
                    while ui.sel.leaf > 0 {
                        assert!(ui.wheel((x, y), true, 1));
                    }
                    assert!(ui.wheel((x, y), false, 0) && ui.sel.leaf == 0);
                    assert!(ui.wheel((x, y), false, 1) && ui.sel.leaf == 1);
                }
            }
        }
    }
}
