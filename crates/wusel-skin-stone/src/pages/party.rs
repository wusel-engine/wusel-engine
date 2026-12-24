// SPDX-License-Identifier: GPL-3.0-or-later

//! Everybody who plays together, on the cornice of the start page: a cloth in
//! the colour of each person at this screen, and a rack with one clay token
//! for each other machine. One button of a fixed size whoever is there; a
//! press on it opens the page with everybody.

use super::{start::Box4, *};
use wusel_ui::party::{Guest, House, Party, SHOWN, plus};

/// Between two cloths.
const GAP: f32 = 12.0;
/// Letters of names on cloths.
const NAME: f32 = 29.0;
const SMALL: f32 = 25.0;

impl Build<'_> {
    /// The area, so many units large. What stands on it stands at its right
    /// end and on its lower edge.
    pub(super) fn company(&self, p: &Party, (w, h): (f32, f32)) -> Node {
        let mut kids: Vec<(Node, Box4)> = Vec::new();
        let rack = if p.afar.is_empty() { 0.0 } else { (w * 0.31).clamp(224.0, 288.0) };
        let room = w - rack - if rack > 0.0 { 16.0 } else { 0.0 };
        match self.cloths(p, (room, h)) {
            Some(all) if h >= 128.0 => {
                kids.extend(all);
                if rack > 0.0 {
                    kids.extend(self.rack(p, (w - rack, 0.0, rack, h)));
                }
            }
            _ => {
                let one = w.min(420.0);
                kids.push((self.one_cloth(p, (one, h)), (w - one, 0.0, one, h)));
            }
        }
        // the button stays as large as its place, whoever comes; what shines is no larger than what
        // stands there
        let least = |of: fn(&Box4) -> f32| kids.iter().map(|k| of(&k.1)).fold(f32::MAX, f32::min).max(0.0);
        let (x, y) = (least(|b| b.0), least(|b| b.1));
        kids.insert(0, (piece("around"), (x, y, w - x, h - y)));
        let kids = kids.into_iter().map(|(n, b)| at(n, b, (w, h))).collect();
        // for whoever hears the page or cannot read a long name
        let names: Vec<String> = p.here.iter().map(|g| g.name.to_string()).chain(p.afar.iter().map(House::label)).collect();
        let help = if names.len() > 1 || p.places == 1 { format!("{}. {}", names.join(", "), p.help) } else { p.help.to_string() };
        press(p.id, stack(kids).fill()).plate(Plate::Page).help(&help)
    }

    /// The same in a row of a page that is only a list.
    pub(super) fn party_row(&self, p: &Party) -> Node {
        let (w, h) = (420.0f32.min(self.inner() - 30.0), 112.0);
        self.company(p, (w, h)).width(Len::Units(w)).height(Len::Units(h)).own(Align::Center)
    }

    /// Everybody here: up to four with whole names, up to twelve on places of
    /// their own. Nothing if there is no room for that.
    fn cloths(&self, p: &Party, (w, h): (f32, f32)) -> Option<Vec<(Node, Box4)>> {
        let n = p.here.len();
        let joins = n < p.places;
        if n <= 4 {
            return self.banners(p, joins, (w, h)).or_else(|| self.two_rows(p, joins, (w, h)));
        }
        self.twelve(p, (w, h))
    }

    /// One beside the other.
    fn banners(&self, p: &Party, joins: bool, (w, h): (f32, f32)) -> Option<Vec<(Node, Box4)>> {
        let high = (h - 34.0).min(116.0);
        let wide = |name: &str| (self.skin.wide(name) * NAME + 36.0).max(high * 1.4);
        // it may stand on two lines
        let word = p.press.split(' ').map(|x| self.skin.wide(x)).fold(0.0, f32::max) * NAME;
        let join = (word.max(self.skin.wide(&p.press) * NAME * 0.56) + 44.0).max(high * 1.3);
        let mut all: Vec<(Option<&Guest>, f32)> = p.here.iter().map(|g| (Some(g), wide(&g.name))).collect();
        all.extend(joins.then_some((None, join)));
        let sum = |all: &[(Option<&Guest>, f32)]| all.iter().map(|a| a.1 + GAP).sum::<f32>() - GAP;
        if all.len() > 4 && sum(&all) > w {
            all.pop();
        }
        if high < 88.0 || sum(&all) > w {
            return None;
        }
        let (mut x, y) = (w - sum(&all), (h - high - 34.0).max(6.0));
        let mut kids = Vec::new();
        for (g, wide) in all {
            kids.push((piece("pole"), (x + wide / 2.0 - 9.0, y - 6.0, 18.0, h - y + 6.0)));
            match g {
                Some(g) => kids.extend(moved(self.cloth(g, (wide, high)), x, y)),
                None => kids.extend(moved(linen(&p.press, 2, (wide, high)), x, y)),
            }
            x += wide + GAP;
        }
        Some(kids)
    }

    /// Long names: two and two.
    fn two_rows(&self, p: &Party, joins: bool, (w, h): (f32, f32)) -> Option<Vec<(Node, Box4)>> {
        let high = ((h - 34.0) / 2.0).min(96.0);
        let cells = (p.here.len() + usize::from(joins)).min(4);
        let cols = cells.div_ceil(2).max(1);
        let wide = ((w + GAP) / cols as f32 - GAP).min(350.0);
        if high < 66.0 || wide < 180.0 {
            return None;
        }
        let left = w - cols as f32 * (wide + GAP) + GAP;
        let top = h - 2.0 * high - 26.0;
        let mut kids = Vec::new();
        for c in 0..cols {
            let x = left + c as f32 * (wide + GAP);
            for x in [x + wide * 0.2, x + wide * 0.8] {
                kids.push((piece("pole"), (x - 8.0, top - 4.0, 16.0, h - top + 4.0)));
            }
        }
        for n in 0..cells {
            let (x, y) = (left + (n % cols) as f32 * (wide + GAP), top + (n / cols) as f32 * (high + 14.0));
            match p.here.get(n) {
                Some(g) => kids.extend(moved(self.cloth(g, (wide, high)), x, y)),
                None => {
                    // on two lines where one is too short
                    let lines = if self.skin.wide(&p.join) * NAME > wide - 20.0 { 2 } else { 1 };
                    kids.extend(moved(linen(&p.join, lines, (wide, high)), x, y));
                }
            }
        }
        Some(kids)
    }

    /// Two rows of places; those nobody has are bare.
    fn twelve(&self, p: &Party, (w, h): (f32, f32)) -> Option<Vec<(Node, Box4)>> {
        let half = p.places.max(p.here.len()).div_ceil(2).max(1);
        let wide = ((w + 8.0) / half as f32 - 8.0).min(100.0);
        let high = ((h - 34.0) / 2.0).min(84.0);
        if wide < 62.0 || high < 46.0 {
            return None;
        }
        let left = w - half as f32 * (wide + 8.0) + 8.0;
        let top = h - 2.0 * high - 26.0;
        let spot = |n: usize| (left + (n % half) as f32 * (wide + 8.0), top + (n / half) as f32 * (high + 14.0));
        let mut kids: Vec<(Node, Box4)> = (0..half).map(|n| (piece("pole"), (spot(n).0 + wide / 2.0 - 8.0, top - 4.0, 16.0, h - top + 4.0))).collect();
        // all with names, or none
        let named = high >= 76.0 && p.here.iter().all(|g| self.skin.wide(&g.name) * SMALL <= wide - 10.0);
        for n in 0..p.places {
            let (x, y) = spot(n);
            let here = p.at(n).or_else(|| p.here.get(n).filter(|g| g.seat >= p.places));
            let cloth = match here {
                Some(g) if named => self.cloth(g, (wide, high)),
                Some(g) => self.bare_cloth(g, (wide, high)),
                None => vec![
                    (Node { off: true, ..piece("linen") }, (0.0, 0.0, wide, high)),
                    (row(vec![note(&(n + 1).to_string()).centered().tone(Tone::Note).wide()]).align(Align::Center, Align::Center), (0.0, 6.0, wide, high - 6.0)),
                ],
            };
            kids.extend(moved(cloth, x, y));
        }
        Some(kids)
    }

    /// Number and device in somebody's colour, the name on a strip below.
    fn cloth(&self, g: &Guest, (w, high): (f32, f32)) -> Vec<(Node, Box4)> {
        let strip = (high * 38.0 / 92.0).max(34.0);
        let large = high > 100.0;
        let (paint, _) = self.paint(g);
        vec![
            (tinted(piece("cloth"), paint), (0.0, 0.0, w, high - strip + 5.0)),
            (piece("hang.name"), (0.0, 0.0, w, high)),
            (self.number(g, (high * 0.32).clamp(24.0, 38.0), large), (0.0, 5.0, w, high - strip - 5.0)),
            (column(vec![label(&g.name).centered().role(if large { Role::Label } else { Role::Note }).lines(1).brief()]).align(Align::Stretch, Align::Center).pad(4.0, 0.0), (0.0, high - strip, w, strip)),
        ]
    }

    /// Only number and device.
    fn bare_cloth(&self, g: &Guest, (w, high): (f32, f32)) -> Vec<(Node, Box4)> {
        vec![
            (tinted(piece("cloth"), self.paint(g).0), (0.0, 0.0, w, high)),
            (piece("hang"), (0.0, 0.0, w, high)),
            (self.number(g, (high * 0.4).clamp(22.0, 32.0), high > 76.0), (0.0, 6.0, w, high - 6.0)),
        ]
    }

    fn number(&self, g: &Guest, size: f32, large: bool) -> Node {
        let ink = Tone::Is(self.paint(g).1);
        let n = label(&(g.seat + 1).to_string()).role(if large { Role::Head } else { Role::Label }).tone(ink);
        row(vec![n, sign_of(g.sign).node(size).tone(ink)]).gap(size * 0.36).align(Align::Center, Align::Center)
    }

    /// The colour of a person, and letters on it.
    fn paint(&self, g: &Guest) -> (Color, Color) {
        let c = g.color(&self.skin.theme);
        (c, ink_of(c))
    }

    /// One cloth for everybody: who came first and how many there are, and
    /// below how many are elsewhere or that more can join.
    pub(super) fn one_cloth(&self, p: &Party, (w, h): (f32, f32)) -> Node {
        let high = (h - 10.0).min(140.0);
        let strip = (high * 60.0 / 146.0).max(38.0);
        let all = (w, h);
        let y = h - high - 4.0;
        let mut kids = vec![at(piece("pole"), (6.0, y - 4.0, 18.0, h - y + 4.0), all), at(piece("pole"), (w - 24.0, y - 4.0, 18.0, h - y + 4.0), all)];
        let above = (0.0, y + 4.0, w, high - strip - 4.0);
        match p.here.first() {
            Some(g) => {
                let (paint, ink) = self.paint(g);
                kids.push(at(tinted(piece("cloth.wide"), paint), (0.0, y, w, high - strip + 6.0), all));
                let mut words = vec![label(&g.name).role(Role::Head).tone(Tone::Is(ink)).lines(1).brief().centered().wide()];
                if p.here.len() > 1 {
                    words.push(label(&format!("+{}", p.here.len() - 1)).role(Role::Head).tone(Tone::Is(ink)).lines(1));
                }
                kids.push(at(piece("hang.wide"), (0.0, y, w, high), all));
                kids.push(at(row(words).gap(12.0).align(Align::Center, Align::Center).fill().pad(20.0, 2.0), above, all));
            }
            None => {
                kids.push(at(piece("hang.wide"), (0.0, y, w, high), all));
                kids.push(at(row(vec![label(&p.join).role(Role::Head).lines(1).centered()]).align(Align::Center, Align::Center).fill(), above, all));
            }
        }
        let (says, mark) = match (&*p.says, &*p.count) {
            ("", "") if p.here.len() < p.places => (&p.join, "people"),
            ("", "") => (&p.press, "people"),
            ("", _) => (&p.count, "ship"),
            _ => (&p.says, "ship"),
        };
        let line = label(says).lines(1).brief();
        let line = if self.skin.wide(says) * 31.0 > w - 90.0 { line.wide() } else { line };
        let words = vec![Mark::Own(mark).node(28.0), line];
        kids.push(at(row(words).gap(10.0).align(Align::Center, Align::Center).fill().pad(16.0, 0.0), (0.0, y + high - strip, w, strip), all));
        stack(kids)
    }

    /// The other machines.
    fn rack(&self, p: &Party, (x, y, w, h): Box4) -> Vec<(Node, Box4)> {
        let (head, line) = (44.0, 40.0);
        let lines = (((h - head - 8.0) / line) as usize).max(1);
        let most = if p.afar.len() <= lines.min(SHOWN) { SHOWN } else { (lines - 1).clamp(1, SHOWN) };
        let (houses, more) = p.afar_shown(most);
        // no higher than it has to be
        let high = (head + (houses.len() + usize::from(more.is_some())) as f32 * line + 14.0).min(h - 4.0).max(120.0f32.min(h));
        let y = y + h - high;
        let says = if p.says.is_empty() { &p.count } else { &p.says };
        // (the board of the Vikings is of dark wood)
        let on = if self.skin.folk.name == "viking" { Tone::Is([0xf6, 0xea, 0xd2, 255]) } else { Tone::Ink };
        let mut says_ = label(says).role(Role::Note).lines(1).brief().tone(on);
        if self.skin.wide(says) * SMALL > w - 74.0 {
            says_ = says_.wide();
        }
        let mut kids = vec![
            (piece("rack"), (x, y, w, high)),
            (row(vec![Mark::Own("ship").node(24.0).tone(on), says_]).gap(8.0).align(Align::Center, Align::Center).pad(18.0, 0.0), (x, y, w, head - 4.0)),
        ];
        let mut at = y + head + 2.0;
        for q in houses {
            let word = |s: &str| label(s).role(Role::Note).lines(1);
            let mut words = vec![word(&q.name).brief().wide()];
            if let Some(s) = q.stand.sign() {
                words.insert(0, sign_of(s).node(22.0).tone(Tone::Ink));
            }
            if q.people.len() > 1 {
                words.push(word(plus("", q.people.len() - 1).trim_start()));
            }
            kids.push((piece("token"), (x + 20.0, at, w - 40.0, line - 4.0)));
            kids.push((row(words).gap(8.0).align(Align::Start, Align::Center).pad(14.0, 0.0), (x + 20.0, at, w - 40.0, line - 4.0)));
            at += line;
        }
        if let Some(m) = more {
            kids.push((row(vec![label(&m).role(Role::Note).lines(1).brief().centered().wide().tone(Tone::Is([0xf6, 0xea, 0xd2, 255]))]).align(Align::Center, Align::Center).pad(10.0, 0.0), (x + 20.0, at, w - 40.0, line - 6.0)));
        }
        kids
    }
}

fn moved(parts: Vec<(Node, Box4)>, x: f32, y: f32) -> Vec<(Node, Box4)> {
    parts.into_iter().map(|(n, b)| (n, (b.0 + x, b.1 + y, b.2, b.3))).collect()
}

/// A cloth without a colour: there is room for one more.
fn linen(says: &str, lines: u16, (w, high): (f32, f32)) -> Vec<(Node, Box4)> {
    // (two lines of the usual letters need 80)
    let role = if lines > 1 && high < 80.0 { Role::Note } else { Role::Label };
    let mut words = vec![label(says).role(role).lines(lines).centered()];
    if high >= 50.0 + 34.0 * lines as f32 + if lines > 1 { 8.0 } else { 0.0 } {
        words.insert(0, Mark::Own("people").node(28.0));
    }
    let words = column(words).gap(0.0).align(Align::Center, Align::Center).pad(8.0, 2.0);
    vec![(piece("linen"), (0.0, 0.0, w, high)), (words, (0.0, 6.0, w, high - 8.0))]
}
