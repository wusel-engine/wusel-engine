//! The keyboard on the screen, for controllers, fingers and a mouse alone.
//! One per person, several at once.
//!
//! On a controller: "confirm" types, and the buttons that work while typing
//! (`Context::Text`) delete and finish; the shoulder buttons move the caret,
//! the triggers switch capitals and signs, "details" is the space.

use crate::{node::*, screen::Room, theme::Plate};
use wusel_input::action::Action;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Do {
    Type(char),
    Shift,
    Signs,
    Left,
    Right,
    Delete,
    Done,
}

pub const KEY: Id = id("keyboard key");
pub const PREVIEW: Id = id("keyboard preview");

/// The keys next to each other, by language; capitals are made from them.
fn letters(language: &str) -> [&'static str; 3] {
    match language.split(['-', '_']).next().unwrap_or("") {
        "de" => ["qwertzuiopü", "asdfghjklöä", "yxcvbnmß-"],
        "fr" => ["azertyuiopé", "qsdfghjklmè", "wxcvbnçàù-"],
        "es" => ["qwertyuiopú", "asdfghjklñó", "zxcvbnmáéí"],
        "ru" => ["йцукенгшщзхъ", "фывапролджэё", "ячсмитьбю-"],
        "pl" => ["qwertyuiopęó", "asdfghjklłąś", "zxcvbnmżźćń"],
        _ => ["qwertyuiop", "asdfghjkl'", "zxcvbnm-"],
    }
}

const SIGNS: [&str; 3] = ["@#&*+=/\\|~", "()[]{}<>%$", ".,:;!?\"'-_"];

/// All keys of a keyboard, row by row, with their ids. `number`: nothing else is typed.
pub fn keys(language: &str, shift: bool, signs: bool, number: bool) -> Vec<Vec<Do>> {
    if number {
        let mut out: Vec<Vec<Do>> = ["789", "456", "123", "-0,"].iter().map(|r| r.chars().map(Do::Type).collect()).collect();
        out.push(vec![Do::Delete, Do::Done]);
        return out;
    }
    let rows = if signs { SIGNS } else { letters(language) };
    let up = |c: char| if shift && c != 'ß' { c.to_uppercase().next().unwrap_or(c) } else { c };
    let mut out = vec!["1234567890".chars().map(Do::Type).collect::<Vec<_>>()];
    out.extend(rows.iter().map(|r| r.chars().map(|c| Do::Type(up(c))).collect::<Vec<_>>()));
    out.push(vec![Do::Shift, Do::Signs, Do::Type(' '), Do::Left, Do::Right, Do::Delete, Do::Done]);
    out
}

pub struct Look<'a> {
    pub language: &'a str,
    pub shift: bool,
    pub signs: bool,
    /// The word on the last key.
    pub done: &'a str,
    pub seat: usize,
    pub secret: bool,
    pub number: bool,
}

/// The ids belong to the person, or two keyboards would be mixed up.
pub fn key_id(seat: usize, row: usize, n: usize) -> Id {
    KEY.at(seat).at(row * 32 + n)
}

pub fn view(l: &Look, room: &Room) -> Node {
    let all = keys(l.language, l.shift, l.signs, l.number);
    // six lines with their gaps have to fit, however large everything is
    let high = ((room.h - 110.0) / 6.0 - 8.0).clamp(36.0, 64.0);
    let high = if room.touch { high.max(room.finger.min((room.h - 90.0) / 6.0 - 8.0)) } else { high };
    let mut kids = Vec::new();
    let mut preview = field("", "", 0).id(PREVIEW.at(l.seat)).height(Len::Units(high)).wide();
    // nobody can go there
    preview.owner = Some(usize::MAX);
    if let Kind::Field { secret, .. } = &mut preview.kind {
        *secret = l.secret;
    }
    kids.push(preview);
    for (r, line) in all.iter().enumerate() {
        let made = line.iter().enumerate().map(|(n, d)| {
            let sized = |s: Sign| row(vec![sign(s, 32.0)]).align(Align::Center, Align::Center);
            let (inside, share) = match d {
                Do::Type(' ') => (sized(Sign::Space), 3.0),
                Do::Type(c) => (row(vec![label(&c.to_string()).centered().wide()]), 1.0),
                Do::Shift => (sized(Sign::Shift).chosen(l.shift), 1.4),
                Do::Signs => (row(vec![label(if l.signs { "ABC" } else { "#+=" }).centered().wide()]), 1.4),
                Do::Left => (sized(Sign::Left), 1.0),
                Do::Right => (sized(Sign::Right), 1.0),
                Do::Delete => (sized(Sign::Delete), if l.number { 1.0 } else { 1.4 }),
                Do::Done => (row(vec![label(l.done).centered().wide()]), 2.0),
            };
            let mut k = press(key_id(l.seat, r, n), inside).plate(if *d == Do::Done { Plate::Main } else { Plate::Key });
            k.pad = crate::geom::Sides::of(-4.0, 0.0);
            k.key = match d {
                Do::Delete => Some(Action::DeleteLetter),
                Do::Done => Some(Action::Confirm),
                Do::Type(' ') => Some(Action::Details),
                Do::Shift => Some(Action::PageUp),
                Do::Signs => Some(Action::PageDown),
                _ => None,
            };
            k.first = if l.number { r == 1 && n == 1 } else { r == 2 && n == 4 };
            k.width(Len::Fill(share)).height(Len::Units(high))
        });
        kids.push(row(made.collect()).gap(8.0));
    }
    let longest = all.iter().map(|r| r.len()).max().unwrap_or(0) as f32;
    let w = (longest * (room.finger + 8.0) + 80.0).max(if l.number { 480.0 } else { 1060.0 }).min(room.w - 16.0);
    column(kids).gap(8.0).plate(Plate::Sheet).width(Len::Units(w))
}
