// SPDX-License-Identifier: GPL-3.0-or-later

//! The panel: a message, five buttons. What the first two of them do depends on the place that
//! the player has pointed at.

use super::entry;
use crate::{
    game::{Action, Game, Inside, Point, Size},
    geom::{Rect, rect},
    item::{Act, Face, Item, Kind, Show},
    look::Pic,
    paint::Painter,
    window::{Leaf, Window},
};
use wusel_formats_s1::content::{icon, pointer, screen};
use wusel_formats_s2::content::io::ButtonColor;

pub const SIZE: (i32, i32) = (352, 40);

/// What the panel depends on.
pub struct Panel<'a> {
    pub game: &'a dyn Game,
    pub mark: Option<Point>,
    pub open: Option<Window>,
    pub road: bool,
    /// The view was moved to a message's place.
    pub away: bool,
    /// Blinks.
    pub lit: bool,
    /// See [`crate::ui::Ui::aid`].
    pub aid: Option<bool>,
    /// A button for everything one can look up.
    pub help: bool,
    /// There are boards beside the panel ([`super::border`]).
    pub boards: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Place,
    Map,
    Statistics,
    Settings,
    Other,
}

fn group(window: Window) -> Group {
    use Window::*;
    match window {
        Node(_) => Group::Place,
        Map => Group::Map,
        First(Leaf::Seek) => Group::Map,
        First(
            Leaf::Statistics
            | Leaf::Settlers
            | Leaf::Idle
            | Leaf::FoodChain
            | Leaf::MaterialChain
            | Leaf::Faces,
        )
        | Statistics | Merchandise | Stock | Buildings | Productivity => Group::Statistics,
        First(Leaf::Food | Leaf::Boards | Leaf::Coal | Leaf::Knights | Leaf::Evacuation)
        | MainMenu | Distribution | Transport | Tools | Military | GameMenu | Save | Load | EndGame | Keyboard => {
            Group::Settings
        }
        _ => Group::Other,
    }
}

/// Whether the player's castle stands at this place.
fn is_castle(game: &dyn Game, at: Point) -> bool {
    use wusel_formats_s2::content::Building;
    game.house(at).is_some_and(|h| h.kind == Building::Headquarters && matches!(h.inside, Inside::Store(_)))
}

impl Panel<'_> {
    fn build(&self) -> (usize, Act) {
        let nothing = (1750, Act::Nothing);
        if self.road {
            return (1774, Act::StopRoad);
        }
        let node = self.mark.map(|at| (at, self.game.node(at)));
        if let Some(Window::Node(at)) = self.open {
            let node = self.game.node(at);
            let star = match node.site.or(node.instead) {
                Some(Size::Mine) => 1773,
                Some(Size::Hut) => 1767,
                Some(_) => 1768,
                None => return nothing,
            };
            return (star, Act::Open(Window::Node(at)));
        }
        let Some((at, node)) = node else { return nothing };
        if self.game.first().is_some_and(|f| f.wants_castle) {
            let place = Act::Game(Action::PlaceCastle(at));
            return if self.game.castle_fits(at) { (1755, place) } else { nothing };
        }
        let window = Act::Open(Window::Node(at));
        match node.site.or(node.instead) {
            _ if node.flag.is_some() => (1758, Act::StartRoad { at, water: false }),
            Some(Size::Mine) => (1752, window),
            Some(Size::Hut) => (1753, window),
            Some(_) => (1754, window),
            None if node.free_for_flag => (1751, Act::Game(Action::SetFlag(at))),
            None => nothing,
        }
    }

    fn pull_down(&self) -> (usize, Act) {
        let nothing = (1757, Act::Nothing);
        let Some(at) = self.mark else { return nothing };
        if self.game.first().is_some_and(|f| f.wants_castle) {
            let window = Window::First(Leaf::Ground(at));
            return (if self.open == Some(window) { 1772 } else { 1766 }, Act::Open(window));
        }
        let node = self.game.node(at);
        match node.flag {
            Some(flag) if !flag.headquarters => (1756, Act::Game(Action::PullDownFlag(at))),
            Some(_) => nothing,
            None if self.game.house(at).is_some() && !is_castle(self.game, at) => {
                (1756, Act::Open(Window::Demolish(at)))
            }
            None if node.road => (1765, Act::Game(Action::DigUpRoad(at))),
            None => nothing,
        }
    }

    /// The five buttons, the message and the way back, for a panel in `at`.
    pub fn items(&self, at: Rect) -> Vec<Item> {
        let group = self.open.map(group);
        let menu = |own: Group, lit: usize, star: usize, window: Window| {
            if group == Some(own) {
                // Pressed again it closes what is open.
                return (star, Act::Open(self.open.unwrap_or(window)));
            }
            (if group.is_some() { lit - 1 } else { lit }, Act::Open(window))
        };
        let buttons = [
            self.build(),
            self.pull_down(),
            menu(Group::Map, 1760, 1769, Window::Map),
            menu(Group::Statistics, 1762, 1770, Window::First(Leaf::Statistics)),
            menu(Group::Settings, 1764, 1771, Window::MainMenu),
        ];
        let mut out: Vec<Item> = buttons
            .into_iter()
            .enumerate()
            .map(|(i, (pic, act))| button(rect(at.x + 64 + 48 * i as i32, at.y + 4, 32, 32), pic, act))
            .collect();
        let news = !self.game.messages().is_empty();
        let paper = if news && self.lit { 1782 } else { 1783 };
        let act = if news { Act::Open(Window::Post) } else { Act::Nothing };
        out.push(button(rect(at.x + 40, at.y + 4, 8, 12), paper, act));
        let back = if self.away { (1784, Act::Game(Action::GoBack)) } else { (1785, Act::Nothing) };
        out.push(button(rect(at.x + 40, at.y + 28, 8, 10), back.0, back.1));
        // our own stand on the boards as the others do
        let face = if self.boards && at.x >= 40 { Face::Bare } else { Face::Raised(ButtonColor::Grey) };
        if let Some(on) = self.aid {
            // beside the panel, in a narrow view above it
            let at = if at.x >= 40 { rect(at.x - 38, at.y + 4, 32, 32) } else { rect(at.x.max(2), at.y - 36, 32, 32) };
            let show = Show::Pic(entry(pointer::LARGE_HOUSE));
            out.push(Item::new(at, Kind::Button { face, show, on }).act(Act::Game(Action::ToggleAid)));
        }
        if self.help {
            // at the other end, on the boards, in a narrow view above it
            let right = at.x + at.w;
            let at = if at.x >= 40 { rect(right + 6, at.y + 4, 32, 32) } else { rect(right - 34, at.y - 36, 32, 32) };
            let show = Show::Pic(entry(icon(super::windows::sign::UNKNOWN)));
            out.push(Item::new(at, Kind::Button { face, show, on: false }).act(Act::Game(Action::Help)));
        }
        out
    }
}

fn button(at: Rect, pic: usize, act: Act) -> Item {
    Item::new(at, Kind::Button { face: Face::Bare, show: Show::Pic(entry(pic)), on: false }).act(act)
}

/// The panel without its buttons.
pub fn draw(p: &mut Painter, at: Rect) {
    let mut put = |pic: Pic, x: i32, y: i32| p.pic(pic, at.x + x, at.y + y);
    for i in 0..6 {
        put(entry(screen::PANEL_GAP + i as usize), 48 + 48 * i, 0);
    }
    for i in 0..5 {
        put(entry(screen::PANEL_STRIP + 2 * i as usize), 64 + 48 * i, 0);
        put(entry(screen::PANEL_STRIP + 2 * i as usize + 1), 64 + 48 * i, 36);
    }
    put(entry(screen::PANEL), 40, 0);
    put(entry(screen::PANEL + 1), 304, 0);
    put(entry(screen::PANEL_SHIELD), 0, 0);
    put(entry(screen::PANEL_SHIELD), 312, 0);
}
