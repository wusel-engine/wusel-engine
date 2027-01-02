// SPDX-License-Identifier: GPL-3.0-or-later

//! The page about the games (kind `files`), the same in every look: nobody
//! has seen anything else of this program when it comes for the first time,
//! often on a phone. So there is little on it, all of it large: the games as
//! tiles beside each other, below them what is to be said about one of them
//! and what can be done, as buttons for a thumb.

use crate::usual::{button, held};
use wusel_ui::{
    draw::Pic,
    node::*,
    page::*,
    screen::{Room, Screen},
    skin::{self, Skin},
    theme::{Plate, Role, Theme},
};

/// Letters on a screen that is held in the hands, in millimetres (the size,
/// as in [`Screen::unit`]).
pub const LETTERS: f32 = 2.55;
/// The smallest letters of all looks, in units.
const SMALLEST: f32 = 22.0;
/// The pages before the main menu.
const BEFORE: [&str; 7] = ["files", "setup", "bought", "anew", "games", "missing", "landscape"];

/// The screen for a page. Nobody can choose larger letters before the main
/// menu, so on a phone the pages there have them from the beginning; all others
/// stay as the player likes them.
pub fn screen(page: &str, s: Screen) -> Screen {
    let wanted = LETTERS * s.mm / SMALLEST;
    if !BEFORE.contains(&page) || !s.touch || s.unit() >= wanted {
        return s;
    }
    Screen { zoom: s.zoom * wanted / s.unit(), ..s }
}

/// How a game is.
fn tone(i: &Item) -> Tone {
    match i.sign {
        Some(Sign::Check) => Tone::Good,
        Some(Sign::Cross) => Tone::Warn,
        // (free of charge, or on its way: good news, in no look the colour of a mistake)
        Some(Sign::Down) => Tone::Good,
        _ => Tone::Ink,
    }
}

/// In a look without boxes, what can be pressed stands in the open: only its
/// slips of paper look like something to choose, and its buttons reach beyond
/// their places.
fn open_air(theme: &Theme) -> bool {
    let card = &theme.looks[Plate::Card as usize];
    card.picture.is_empty() && card.fill[3] == 0
}

/// How much there is room for.
#[derive(Clone, Copy, PartialEq)]
enum Space {
    /// Large letters on a small window: only what has to be said.
    Little,
    /// A phone, for example.
    Low,
    Plenty,
}

fn tile(i: &Item, chosen: bool, space: Space, plate: Plate, emblem: Option<Pic>) -> Node {
    let drawing = |p: Pic, w: f32, h: f32| {
        let mut n = picture(p, w, h);
        if let Kind::Picture { fit, .. } = &mut n.kind {
            *fit = Fit::Whole;
        }
        n
    };
    let number = label(&i.badge).centered();
    let mut kids = Vec::new();
    match (space, emblem) {
        // the name has the number in it
        (Space::Little, _) => {}
        (Space::Low, Some(p)) => kids.push(row(vec![drawing(p, 84.0, 60.0).spare(), number.role(Role::Head)]).gap(8.0).align(Align::Center, Align::Center)),
        (Space::Low, None) => kids.push(number.role(Role::Head)),
        (Space::Plenty, Some(p)) => {
            kids.push(drawing(p, 100.0, 130.0).wide());
            kids.push(number.role(Role::Head));
        }
        (Space::Plenty, None) => kids.push(number.role(Role::Title)),
    }
    kids.push(label(&i.name).lines(if space == Space::Little { 3 } else { 2 }).centered());
    // what is chosen has a colour of its own
    let tone = if chosen { Tone::Ink } else { tone(i) };
    kids.push(match (i.progress, i.sign) {
        (Some(p), _) => progress(p).wide(),
        (None, Some(s)) if space == Space::Little => row(vec![sign(s, 36.0).tone(tone)]).align(Align::Center, Align::Center),
        // (what somebody needs for it would make the tile so wide that the last one has a row of its own)
        _ => label(&i.note).lines(if i.note.chars().count() > 16 { 2 } else { 1 }).tone(tone).centered(),
    });
    let n = column(kids).gap(if space == Space::Plenty { 8.0 } else { 0.0 }).align(Align::Stretch, Align::Center);
    held(i, press(i.id, n).plate(plate).chosen(chosen)).help(&i.note)
}

/// A button nobody can miss.
fn big(i: &Item, first: bool, low: bool) -> Node {
    let name = label(&i.name).role(if low { Role::Label } else { Role::Head }).lines(2);
    let mut names = vec![name];
    if !i.note.is_empty() {
        names.push(label(&i.note));
    }
    let mut kids: Vec<Node> = i.sign.map(|s| sign(s, 40.0)).into_iter().collect();
    kids.push(column(names).gap(0.0).wide());
    let n = press(i.id, row(kids)).plate(if first { Plate::Main } else { Plate::Button }).least(0.0, if low { 80.0 } else { 96.0 });
    held(i, n).help(&i.help)
}

pub fn arrange(page: &Page, room: &Room, skin: &dyn Skin) -> Node {
    let theme = skin.theme();
    let space = match () {
        _ if room.w < 1000.0 || room.h < 560.0 => Space::Little,
        _ if room.h < 850.0 => Space::Low,
        _ => Space::Plenty,
    };
    let low = space != Space::Plenty;
    let gap = if low { 10.0 } else { 24.0 };
    let open = open_air(theme);
    let items = |slot: &str| match page.part(slot) {
        Some(Body::Items(l)) => l.items.to_vec(),
        _ => Vec::new(),
    };

    // beside the title there is room for one button, or for all of them
    let mut beside = items("more");
    let below = beside.split_off(if space == Space::Little { 1.min(beside.len()) } else { beside.len() });
    let mut top = Vec::new();
    if let Some(word) = &page.back {
        top.push(icon_button(BACK, Sign::Left, word).key(wusel_input::action::Action::Back));
    }
    top.push(if low { head(&page.title) } else { title(&page.title) }.wide());
    top.extend(beside.iter().map(|i| button(i, true)));
    let mut kids = vec![row(top).gap(12.0)];

    if let Some(Body::Items(l)) = page.part("main") {
        let plate = if open { Plate::Key } else { Plate::Card };
        let tiles = l.items.iter().enumerate().map(|(n, i)| {
            let there = !matches!(i.sign, Some(Sign::Lock | Sign::Cross));
            tile(i, l.chosen == Some(n), space, plate, skin.emblem(i.id, there))
        });
        kids.push(grid(100.0, l.items.len(), tiles.collect()).id(l.id).gap(if low { 8.0 } else { 16.0 }));
    }

    let mut said = Vec::new();
    if let Some(Body::Story { title, text, .. }) = page.part("story") {
        said.push(head(title).lines(2));
        said.push(rich(text));
    }
    let (first, more): (Vec<Item>, Vec<Item>) = items("act").into_iter().partition(|i| i.rank == Rank::Main);
    let mut acts: Vec<Node> = first.iter().enumerate().map(|(n, i)| big(i, n == 0, low)).collect();
    acts.extend(more.iter().chain(&below).map(|i| button(i, true)));
    // (both move, and where there is little room one line of each is enough)
    let said = scroll(page.id.at(1), column(said).gap(6.0)).least(0.0, 90.0);
    // (the first of them may be a flag on a pole)
    let mut acts = column(acts).gap(10.0).pad(if open { 8.0 } else { 4.0 }, 4.0);
    if open {
        acts.pad.top = 34.0;
    }
    let acts = scroll(page.id.at(2), acts).least(0.0, 90.0);
    kids.push(if room.w < 800.0 {
        column(vec![said, acts.height(Len::Fit).most(0.0, room.h * 0.4)]).gap(gap).fill()
    } else {
        row(vec![said.width(Len::Fill(1.25)).tall(), acts.width(Len::Fill(1.0)).tall()]).gap(28.0).fill()
    });

    if let (Some(Body::Explain(n)), true) = (page.part("help"), room.h >= 900.0) {
        kids.push(explain(*n).wide());
        kids.extend(skin::hints(page));
    }
    // on a large screen a page of its own in the middle, not letters far apart
    // (and mist reaches beyond it)
    let high = if open { 880.0 } else { 1000.0 };
    let all = column(kids).gap(gap).fill().most(theme.page_width.min(1500.0), high).plate(Plate::Panel);
    let (x, y) = if low { (8.0, 6.0) } else { (24.0, 20.0) };
    column(vec![all]).align(Align::Center, Align::Center).fill().pad(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_can_be_read_on_a_phone() {
        for (w, h, mm) in [(2400.0, 1080.0, 15.7), (1600.0, 720.0, 10.5), (2992.0, 1344.0, 19.5), (2560.0, 1600.0, 10.0)] {
            let s = Screen::new(w, h).touched(mm);
            let k = screen("files", s).unit();
            assert!(SMALLEST * k / mm > 2.5, "{w} x {h}: {} mm", SMALLEST * k / mm);
            assert_eq!(screen("start", s), s);
        }
        // whoever has chosen larger ones already keeps them, and a desk is no phone
        let large = Screen::new(2400.0, 1080.0).touched(15.7).zoomed(2.0);
        assert_eq!(screen("files", large), large);
        let desk = Screen::new(1920.0, 1080.0);
        assert_eq!(screen("files", desk), desk);
    }
}
