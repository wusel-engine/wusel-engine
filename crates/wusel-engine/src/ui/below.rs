// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands below the side panel with fewer pages (option `modern_panel`), and the page where the
//! player says so: boxes that can be there or not, in any order, open or folded up to a line with
//! their name. Without that option two other ones say what is there (`stock_view`, `second_view`),
//! and with it they do so until somebody has changed something on the page.

use super::edges::WIDTH;
use super::plate::Look;
use super::signs::Sign;
use super::{Extra, Local, Ui, tables};
use crate::glance;
use wusel_formats::guidat::Container;

/// A box below the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    /// Goods and people of one's choice (`glance.rs`).
    Numbers,
    Groups,
    /// The original's overview.
    Overview,
    /// The original's second view of the map.
    View,
}

/// All of them, with their names in the settings: never change these.
const PARTS: [(Part, &str); 4] = [(Part::Numbers, "numbers"), (Part::Groups, "groups"), (Part::Overview, "overview"), (Part::View, "view")];

const CORNER: &str = "corner";

impl Part {
    /// The box is one of the game's own.
    fn container(self) -> Option<usize> {
        match self {
            Part::Overview => Some(tables::OVERVIEW),
            Part::View => Some(tables::WINDOW),
            _ => None,
        }
    }

    fn name(self) -> String {
        match self {
            Part::Numbers => tr!("ui-below-numbers"),
            Part::Groups => tr!("ui-below-groups"),
            Part::Overview => tr!("ui-below-overview"),
            Part::View => tr!("opt-second-view"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub part: Part,
    pub on: bool,
    pub folded: bool,
}

/// Something is done with a box on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Do {
    /// There or not.
    Turn,
    Fold,
    /// It is taken, to be pulled to another place; let go where it was, it goes one down.
    Take,
}

/// So high is a line with a name, on the page and below the panel.
pub(super) const ROW: u16 = 19;
const FOLDED: i32 = 22;
/// The first line of the page.
const FIRST: u16 = 45;

/// What is there as these two options have it: `stock_view` and `second_view`.
fn lines_of([stocks, view]: [i32; 2]) -> Vec<Line> {
    let on = |part| match part {
        Part::Numbers | Part::Groups => stocks == glance::NUMBERS,
        Part::Overview => matches!(stocks, glance::PANEL | glance::BOTH),
        Part::View => stocks != glance::NUMBERS && view == 0,
    };
    let mut all: Vec<Line> = PARTS.iter().map(|&(part, _)| Line { part, on: on(part), folded: false }).collect();
    // (what is there comes first)
    all.sort_by_key(|l| !l.on);
    all
}

fn options() -> [i32; 2] {
    ["stock_view", "second_view"].map(crate::options::value)
}

/// What the option `stock_view` has to say for these boxes, and for the bar at the top right.
fn stocks_of(bar: bool, lines: &[Line]) -> i32 {
    let is = |part| lines.iter().any(|l| l.part == part && l.on);
    match (bar, is(Part::Overview)) {
        (true, true) => glance::BOTH,
        (true, false) => glance::CORNER,
        (false, _) if is(Part::Numbers) => glance::NUMBERS,
        (false, true) => glance::PANEL,
        (false, false) => glance::NOTHING,
    }
}

/// The boxes when that option has been changed: the one it means comes first, the others stay.
fn with_stocks(mut lines: Vec<Line>, stocks: i32) -> Vec<Line> {
    for l in &mut lines {
        match l.part {
            Part::Numbers => l.on = stocks == glance::NUMBERS,
            Part::Overview => l.on = matches!(stocks, glance::PANEL | glance::BOTH),
            _ => continue,
        }
        l.folded &= !l.on;
    }
    lines.sort_by_key(|l| !(l.on && matches!(l.part, Part::Numbers | Part::Overview)));
    lines
}

/// Those two options want this box below the panel.
pub(super) fn is_asked(part: Part) -> bool {
    lines_of(options()).iter().any(|l| l.part == part && l.on)
}

/// For the settings: what the options were, and then every box, `-` before those that are not there
/// and `.` before those that are folded up.
/// `corner`: the second view is over the land.
fn written([stocks, view]: [i32; 2], lines: &[Line], corner: bool) -> String {
    let name = |part| PARTS.iter().find(|p| p.0 == part).map_or("", |p| p.1);
    let mut out = format!("{stocks}{view}");
    for l in lines {
        out += &format!(",{}{}{}", if l.on { "" } else { "-" }, if l.folded { "." } else { "" }, name(l.part));
    }
    if corner {
        out += &format!(",{CORNER}");
    }
    out
}

#[cfg(not(test))]
fn kept() -> String {
    crate::settings::get().panel_below
}

#[cfg(not(test))]
fn keep(all: String) {
    crate::settings::update(|s| s.panel_below = all);
}

#[cfg(test)]
thread_local! {
    /// (each test has settings of its own)
    pub(super) static KEPT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

#[cfg(test)]
fn kept() -> String {
    KEPT.with_borrow(String::clone)
}

#[cfg(test)]
fn keep(all: String) {
    KEPT.set(all);
}

/// What was written, if the options are still the same: whoever changes them wants what they say.
fn read(kept: &str, now: [i32; 2]) -> Option<(Vec<Line>, bool)> {
    let mut words = kept.split(',');
    if words.next()? != format!("{}{}", now[0], now[1]) {
        return None;
    }
    let mut all: Vec<Line> = Vec::new();
    let mut corner = false;
    for word in words {
        corner |= word == CORNER;
        let name = word.trim_start_matches(['-', '.']);
        let marks = &word[..word.len() - name.len()];
        let Some(&(part, _)) = PARTS.iter().find(|p| p.1 == name) else { continue };
        if all.iter().all(|l| l.part != part) {
            all.push(Line { part, on: !marks.contains('-'), folded: marks.contains('.') });
        }
    }
    // (one that a later version has is there for whoever switches it on)
    for (part, _) in PARTS {
        if all.iter().all(|l| l.part != part) {
            all.push(Line { part, on: false, folded: false });
        }
    }
    Some((all, corner))
}

/// Where a box is, or the line with its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Placed {
    pub part: Part,
    pub folded: bool,
    pub y: i32,
    pub high: i32,
}

/// A box that wants to be there: how high it is with much room, and how high with little.
#[derive(Clone, Copy, Debug)]
struct Wish {
    part: Part,
    folded: bool,
    all: i32,
    least: i32,
}

/// From this height on, one below the other, in the order of the player. Those without room are left
/// out, and then the first ones get more of it if there is any left.
fn stack(top: i32, room: i32, wishes: &[Wish]) -> Vec<Placed> {
    let mut left = room;
    let mut there = Vec::new();
    for w in wishes {
        if w.least <= left {
            left -= w.least;
            there.push(*w);
        }
    }
    let mut y = top;
    let place = |w: Wish| {
        let more = w.all - w.least;
        let high = if more <= left { w.all } else { w.least };
        left -= high - w.least;
        y += high;
        Placed { part: w.part, folded: w.folded, y: y - high, high }
    };
    there.into_iter().map(place).collect()
}

/// What is kept of all that between two frames.
#[derive(Default)]
pub(super) struct Below {
    lines: Vec<Line>,
    /// Those that have room.
    pub placed: Vec<Placed>,
    /// Where the last of them ends.
    pub end: i32,
    /// The box that is being pulled on the page, since which height of the pointer, and whether it
    /// has gone somewhere.
    pull: Option<(Part, f32, bool)>,
    /// The second view is a window over the land (`in_land.rs`): always, or until it is closed; and
    /// where it is now.
    pub corner: bool,
    pub looks: bool,
    pub in_land: Option<[f32; 4]>,
}

impl Below {
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

impl Ui {
    /// The player wants this below the panel, and the second view as it is now.
    pub(super) fn keep_below(&mut self, lines: Vec<Line>) {
        keep(written(options(), &lines, self.modern.below.corner));
        self.modern.below.lines = lines;
    }

    /// The same, and the option for the stocks says it, too: the bar and the boxes agree.
    fn keep_stocks(&mut self, bar: bool, lines: Vec<Line>) {
        let stocks = stocks_of(bar, &lines);
        // (the tests share their options)
        if stocks != glance::view() && crate::options::may_open_settings() && !cfg!(test) {
            crate::options::choose([("stock_view", stocks)]);
        }
        self.keep_below(lines);
    }

    /// The bar at the top right comes instead of the boxes with the same, or goes.
    pub(super) fn turn_bar(&mut self) {
        let bar = !glance::bar();
        let mut lines = self.modern.below.lines.clone();
        if bar {
            lines = with_stocks(lines, glance::CORNER);
        }
        self.keep_stocks(bar, lines);
    }

    /// The option for the stocks was changed at the bar or in its list.
    pub(super) fn follow_stocks(&mut self) {
        if self.is_modern() {
            self.keep_below(with_stocks(self.modern.below.lines.clone(), glance::view()));
        }
        self.tell_room_below();
    }

    /// This box is wanted, open or folded up.
    pub(super) fn wants(&self, part: Part) -> bool {
        self.modern.below.lines.iter().any(|l| l.part == part && l.on)
    }

    /// Once per frame, before anything asks for them.
    pub(super) fn settle_below(&mut self) {
        let now = options();
        let mine = if self.is_modern() { read(&kept(), now) } else { None };
        (self.modern.below.lines, self.modern.below.corner) = mine.unwrap_or_else(|| (lines_of(now), false));
        let [numbers, groups] = [Part::Numbers, Part::Groups].map(|p| self.wants(p));
        self.glance.settle(numbers, groups, self.is_modern());
    }

    /// Where a box has its place now, if it is open.
    pub(super) fn below_at(&self, part: Part) -> Option<Placed> {
        self.modern.below.placed.iter().find(|p| p.part == part && !p.folded).copied()
    }

    /// Where everything below the panel is, when it is known what is in it.
    pub(super) fn arrange_below(&mut self) {
        let top = self.pages_end();
        let room = self.screen.1 as i32 - top;
        let mut wishes = Vec::new();
        for l in self.modern.below.lines.clone().into_iter().filter(|l| l.on) {
            let [all, least] = match l.part.container() {
                _ if l.folded => [FOLDED; 2],
                Some(c) => [self.container(c).map_or(0, |c| c.height.into()); 2],
                None if l.part == Part::Groups => self.groups_high(),
                None => self.numbers_high(room),
            };
            // (without a group there is nothing to show)
            if all > 0 {
                wishes.push(Wish { part: l.part, folded: l.folded, all, least });
            }
        }
        let placed = stack(top, room, &wishes);
        self.modern.below.end = placed.last().map_or(top, |p| p.y + p.high);
        self.modern.below.placed = placed;
        for part in [Part::Overview, Part::View] {
            let Some(c) = part.container() else { continue };
            if let (Some(p), Some(own)) = (self.below_at(part), self.container(c)) {
                let page = Container { y: p.y as u16, ..own.clone() };
                self.lay_as_it_is(c, page);
            }
        }
        self.arrange_view();
        self.open_below();
        for p in self.modern.below.placed.clone().into_iter().filter(|p| p.folded) {
            let words = Extra::local([0.0, p.y as f32, WIDTH, p.high as f32], p.part.name(), Local::Below(p.part, Do::Fold));
            self.extras.push(Extra { look: Look::Sign(Sign::Folded), tip: Some(tr!("ui-below-open")), ..words });
        }
    }

    /// Where the pages of the panel end.
    pub(super) fn pages_end(&self) -> i32 {
        let pages = self.open.iter().filter_map(|d| self.container(d.container)).filter(|c| matches!(c.slot, 0 | 2 | 6));
        pages.map(|c| i32::from(c.y) + i32::from(c.height)).max().unwrap_or(600)
    }

    /// Where the land begins in the lowest rows of the window, so many: beside the panel, and beside
    /// a wide page that reaches down to there.
    pub(super) fn beside_pages(&self, rows: f32) -> f32 {
        let top = self.screen.1 as f32 - rows;
        let pages = self.open.iter().filter_map(|d| self.page(d.container)).filter(|c| matches!(c.slot, 0 | 2 | 6));
        let low = pages.filter(|c| f32::from(c.y) + f32::from(c.height) > top);
        low.map(|c| f32::from(c.x) + f32::from(c.width)).fold(super::edges::WIDTH, f32::max)
    }

    /// Where the panel ends with all that is below it.
    pub(super) fn below_end(&self) -> i32 {
        self.modern.below.end.max(self.pages_end())
    }

    /// The game's own boxes below the panel are open or not.
    pub(super) fn open_below(&mut self) {
        for part in [Part::Overview, Part::View] {
            let Some(c) = part.container() else { continue };
            let Some((slot, bottom)) = self.container(c).map(|k| (k.slot, i64::from(k.y) + i64::from(k.height))) else { continue };
            let there = if self.is_modern() {
                self.below_at(part).is_some() || part == Part::View && self.view_in_land().is_some()
            } else {
                bottom <= i64::from(self.screen.1) && self.wants(part) && !(part == Part::View && self.glance.takes_window())
            };
            if there && !self.is_open(c) {
                self.open_container(c);
            } else if !there && self.is_open(c) {
                self.close_slot(slot);
            }
        }
    }

    /// The lines of the page, from its upper left corner.
    pub(super) fn list_below(&mut self, [x, y]: [f32; 2]) {
        let pull = self.modern.below.pull;
        for (i, l) in self.modern.below.lines.clone().into_iter().enumerate() {
            let top = y + f32::from(FIRST + ROW * i as u16);
            let missing = l.on && !self.modern.below.placed.iter().any(|p| p.part == l.part);
            let tip = match l.part {
                Part::Groups if missing && self.glance.has_no_groups() => tr!("ui-below-no-groups"),
                _ if missing => tr!("ui-below-no-room"),
                Part::Numbers => tr!("ui-below-numbers-tip"),
                Part::Groups => tr!("ui-below-groups-tip"),
                Part::Overview => tr!("ui-below-overview-tip"),
                Part::View => tr!("opt-second-view-desc"),
            };
            let of = |what| Local::Below(l.part, what);
            let place = |left: f32, wide: f32| [x + left, top, wide, f32::from(ROW - 1)];
            self.extras.push(Extra { look: Look::Switch, on: l.on, tip: Some(tip), ..Extra::local(place(0.0, 134.0), l.part.name(), of(Do::Turn)) });
            let (sign, tip) = if l.folded { (Sign::Folded, tr!("ui-below-open")) } else { (Sign::Down, tr!("ui-below-fold")) };
            self.extras.push(Extra { look: Look::Sign(sign), off: !l.on, tip: Some(tip), ..Extra::local(place(135.0, 19.0), "", of(Do::Fold)) });
            let held = pull.is_some_and(|p| p.0 == l.part);
            self.extras.push(Extra { look: Look::Sign(Sign::Grip), on: held, tip: Some(tr!("ui-below-pull")), ..Extra::local(place(156.0, 20.0), "", of(Do::Take)) });
        }
    }

    pub(super) fn do_below(&mut self, part: Part, what: Do) {
        let mut lines = self.modern.below.lines.clone();
        let Some(l) = lines.iter_mut().find(|l| l.part == part) else { return };
        match what {
            Do::Turn => {
                l.on = !l.on;
                let on = l.on;
                if part == Part::View && on {
                    // (there is one)
                    (self.modern.below.corner, self.modern.below.looks) = (false, false);
                }
                if matches!(part, Part::Numbers | Part::Overview) {
                    // (numbers of one's own are in the bar or in the box)
                    self.keep_stocks(glance::bar() && !(part == Part::Numbers && on), lines);
                    self.tell_room_below();
                    return;
                }
            }
            Do::Fold => l.folded = !l.folded,
            Do::Take => {
                self.modern.below.pull = Some((part, self.pointer.1, false));
                return;
            }
        }
        self.keep_below(lines);
    }

    /// The pointer moves with a box of the page.
    pub(super) fn pull_below(&mut self, y: f32) {
        let Some((part, from, _)) = self.modern.below.pull else { return };
        let steps = ((y - from) / f32::from(ROW)).round() as isize;
        let mut lines = self.modern.below.lines.clone();
        let Some(at) = lines.iter().position(|l| l.part == part) else { return };
        let to = at.saturating_add_signed(steps).min(lines.len() - 1);
        if to != at {
            let line = lines.remove(at);
            lines.insert(to, line);
            // (it lies under the pointer as before)
            let went = (to as f32 - at as f32) * f32::from(ROW);
            self.modern.below.pull = Some((part, from + went, true));
            self.keep_below(lines);
        }
    }

    /// It is let go. A click alone moves it, too, one down and from the end to the start: for those who
    /// have no pointer to pull with.
    pub(super) fn drop_below(&mut self) {
        let Some((part, _, false)) = self.modern.below.pull.take() else { return };
        let mut lines = self.modern.below.lines.clone();
        let Some(at) = lines.iter().position(|l| l.part == part) else { return };
        if at + 1 == lines.len() {
            lines.rotate_right(1);
        } else {
            lines.swap(at, at + 1);
        }
        self.keep_below(lines);
    }

    /// What the original has there, or what is recommended.
    pub(super) fn reset_below(&mut self, original: bool) {
        let of = |key: &str| crate::options::find(key).map_or(0, |o| o.presets[if original { crate::options::VANILLA } else { crate::options::RECOMMENDED }]);
        (self.modern.below.corner, self.modern.below.looks) = (false, false);
        // (the tests share their options)
        if crate::options::may_open_settings() && !cfg!(test) {
            crate::options::choose(["stock_view", "second_view", "clock", "menu_names"].map(|key| (key, of(key))));
        }
        self.keep_below(lines_of(["stock_view", "second_view"].map(of)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wish(part: Part, all: i32, least: i32) -> Wish {
        Wish { part, folded: false, all, least }
    }

    /// Without a word from the player it is what the options say, and what the player says stays until
    /// one of them changes.
    #[test]
    fn the_players_boxes_are_kept() {
        let on = |now| lines_of(now).into_iter().filter(|l| l.on).map(|l| l.part).collect::<Vec<_>>();
        assert_eq!(on([0, 0]), [Part::Overview, Part::View]);
        assert_eq!(on([0, 1]), [Part::Overview]);
        assert_eq!(on([1, 0]), [Part::View]);
        assert_eq!(on([2, 0]), [Part::Overview, Part::View]);
        assert_eq!(on([3, 0]), [Part::View]);
        assert_eq!(on([4, 0]), [Part::Numbers, Part::Groups]);
        assert!(on([3, 1]).is_empty());
        let mut mine = lines_of([3, 1]);
        mine.swap(0, 3);
        (mine[0].on, mine[2].on, mine[2].folded, mine[3].folded) = (true, true, true, true);
        for corner in [false, true] {
            let kept = written([3, 1], &mine, corner);
            assert_eq!(read(&kept, [3, 1]), Some((mine.clone(), corner)));
        }
        let kept = written([3, 1], &mine, true);
        assert_eq!(read(&kept, [3, 0]), None);
        assert_eq!(read("", [3, 1]), None);
        // (by hand, or from another version)
        let (odd, corner) = read("31,overview,what,-overview,.view", [3, 1]).unwrap();
        assert!(!corner);
        assert_eq!(odd.iter().map(|l| (l.part, l.on, l.folded)).collect::<Vec<_>>(), [
            (Part::Overview, true, false),
            (Part::View, true, true),
            (Part::Numbers, false, false),
            (Part::Groups, false, false)
        ]);
    }

    /// The bar and the boxes show the same only if somebody wants both.
    #[test]
    fn the_bar_and_the_boxes_agree() {
        for stocks in [glance::PANEL, glance::CORNER, glance::BOTH, glance::NOTHING, glance::NUMBERS] {
            let bar = matches!(stocks, glance::CORNER | glance::BOTH);
            assert_eq!(stocks_of(bar, &lines_of([stocks, 0])), stocks);
            for before in 0..=4 {
                let lines = with_stocks(lines_of([before, 0]), stocks);
                assert_eq!(stocks_of(bar, &lines), stocks, "{before}: {lines:?}");
                let is = |part| lines.iter().any(|l| l.part == part && l.on);
                assert!(is(Part::Groups) == (before == glance::NUMBERS) && is(Part::View) == (before != glance::NUMBERS), "{before}, {stocks}: {lines:?}");
            }
        }
        // the box that comes back is the first one, and open
        let mut lines = lines_of([glance::NOTHING, 0]);
        lines.iter_mut().for_each(|l| l.folded = true);
        let back = with_stocks(lines, glance::PANEL);
        assert_eq!((back[0].part, back[0].on, back[0].folded), (Part::Overview, true, false));
    }

    /// One below the other within the room, and nothing that is in the way of what comes first.
    #[test]
    fn boxes_have_room() {
        let all = [wish(Part::Numbers, 150, 60), wish(Part::Groups, 100, 46), wish(Part::Overview, 168, 168), wish(Part::View, 256, 256)];
        for room in 0..900 {
            let placed = stack(600, room, &all);
            let mut y = 600;
            for p in &placed {
                let w = all.iter().find(|w| w.part == p.part).unwrap();
                assert!(p.y == y && [w.least, w.all].contains(&p.high), "{room}: {placed:?}");
                y += p.high;
            }
            assert!(y <= 600 + room, "{room}: {placed:?}");
            // (whoever has all the room gets everything)
            assert!(room < 674 || placed.iter().map(|p| p.high).sum::<i32>() == 674, "{room}: {placed:?}");
            assert!(room < 530 || placed.len() == 4, "{room}: {placed:?}");
        }
        // the first one comes first, and one without room does not keep the next ones away
        assert_eq!(stack(0, 170, &[all[3], all[2]]).iter().map(|p| p.part).collect::<Vec<_>>(), [Part::Overview]);
        assert_eq!(stack(0, 260, &[all[3], all[2]]).iter().map(|p| p.part).collect::<Vec<_>>(), [Part::View]);
    }
}
