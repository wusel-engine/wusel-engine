//! Text from the system's own keyboard on the screen of a phone or tablet.
//!
//! Such a keyboard is no keyboard: it corrects words that were written long ago, writes whole ones
//! where a finger swiped over the letters, and has languages without keys. So the system has a
//! text of its own of the field somebody writes in, and changes that. The program asks for it once
//! per picture ([`Said`]), and [`Keyboard`] makes of it what every reader of ours understands: take
//! so many letters away at the end, then add these ([`change`]). It also says when the system has to
//! hear something: another field, or a field that did not take what was written.
//!
//! What was written goes the way of all input, as winit's `Ime::Commit`. The few things in it that
//! are no text are characters nobody can write ([`Entry`]).

use crate::{
    action::{Action, Context},
    device::EventKind,
    mapper::{Act, Phase},
};

/// The system has a keyboard for fingers here, and people expect that one.
pub const SYSTEM: bool = cfg!(target_os = "android");

/// What the system's keyboard says besides letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// What follows happens at the end of the text, wherever the caret is.
    End,
    /// The last letter goes.
    Erase,
    /// Its key for "done".
    Done,
    /// Somebody put it away: they do not write any more. The text stays as it is, and nothing is sent.
    Closed,
}

/// (Private characters of Unicode's last but one plane: no keyboard and no clipboard has them.)
const MARKS: [(char, Entry); 4] =
    [('\u{F0000}', Entry::End), ('\u{F0001}', Entry::Erase), ('\u{F0002}', Entry::Done), ('\u{F0003}', Entry::Closed)];

impl Entry {
    pub fn mark(self) -> char {
        MARKS[self as usize].0
    }

    /// The key that does the same.
    pub fn act(self) -> Option<Act> {
        let action = match self {
            Entry::Erase => Action::DeleteLetter,
            Entry::Done => Action::Confirm,
            Entry::End | Entry::Closed => return None,
        };
        Some(Act { context: Context::Text, action, phase: Phase::Down, amount: 1.0 })
    }
}

/// What came from an input method, piece by piece.
pub fn pieces(all: &str) -> Vec<EventKind> {
    let mut out: Vec<EventKind> = Vec::new();
    for c in all.chars() {
        if let Some((_, e)) = MARKS.iter().find(|m| m.0 == c) {
            out.push(EventKind::Entry(*e));
        } else if !c.is_control() {
            match out.last_mut() {
                Some(EventKind::Text(t)) => t.push(c),
                _ => out.push(EventKind::Text(c.into())),
            }
        }
    }
    out
}

/// What makes `after` of `before`, for [`pieces`]; empty if they are the same.
pub fn change(before: &str, after: &str) -> String {
    if before == after {
        return String::new();
    }
    let same: usize = before.chars().zip(after.chars()).take_while(|(a, b)| a == b).map(|c| c.0.len_utf8()).sum();
    let gone = before[same..].chars().map(|_| Entry::Erase.mark());
    std::iter::once(Entry::End.mark()).chain(gone).chain(after[same..].chars()).collect()
}

/// What the keyboard should be like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Names, messages, searches: with everything that helps.
    #[default]
    Words,
    /// Codes and numbers: nothing is suggested or corrected.
    Code,
    /// The same, and nobody else sees or remembers it.
    Secret,
}

/// A field that somebody writes in now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    /// Another field has another number.
    pub id: u64,
    pub text: String,
    /// So many characters; 0: as many as they like.
    pub most: usize,
    pub kind: Kind,
    /// From where to where it reaches down the window, in pixels, with what has to be seen beside it.
    /// `None`: whoever has the field keeps it free themselves.
    pub at: Option<[f32; 2]>,
}

/// What the system has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Show it for a field with this text.
    Show { turn: i32, text: String, most: usize, kind: Kind },
    /// The field has another text than the system thinks, unless something was written since.
    Correct { turn: i32, text: String, seen: i32 },
    Hide,
}

/// How things are with the system's keyboard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    /// For which [`Order::Show`].
    pub turn: i32,
    /// How often somebody has changed the text since then.
    pub seen: i32,
    pub done: bool,
    pub closed: bool,
    /// So many pixels at the lower edge of the window are under it.
    pub covered: u32,
    pub text: String,
}

impl Said {
    /// The numbers in the first line, then the text.
    pub fn read(all: &str) -> Option<Said> {
        let (head, text) = all.split_once('\n')?;
        let n: Vec<i32> = head.split(' ').map(str::parse).collect::<Result<_, _>>().ok()?;
        let [turn, seen, done, closed, covered] = n[..] else { return None };
        Some(Said { turn, seen, done: done != 0, closed: closed != 0, covered: covered.max(0) as u32, text: text.into() })
    }
}

/// So many seconds a field has for taking in what was written.
const SETTLED: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Writes,
    /// The end was said, and the field should be left any moment.
    Done,
    Closed,
}

/// Between the system's keyboard and the fields of the program.
#[derive(Debug, Default)]
pub struct Keyboard {
    turn: i32,
    /// The field it is there for.
    of: Option<(u64, State)>,
    seen: i32,
    /// What the field has as soon as it has taken in everything.
    text: String,
    /// What it had last, and for how many seconds nothing has changed.
    had: String,
    rest: f32,
    covered: u32,
}

impl Keyboard {
    /// Somebody has to ask what it says: it is there, or on its way out.
    pub fn is_busy(&self) -> bool {
        self.of.is_some() || self.covered > 0
    }

    /// So many pixels at the lower edge of the window are under it.
    pub fn covered(&self) -> u32 {
        self.covered
    }

    /// Once per picture. `said`: if there is anything new. Out come what the system has to do and
    /// what was written ([`pieces`]).
    pub fn step(&mut self, field: Option<&Field>, said: Option<Said>, seconds: f32) -> (Option<Order>, String) {
        if let Some(s) = &said {
            self.covered = s.covered;
        }
        let Some(field) = field else { return (self.of.take().map(|_| Order::Hide), String::new()) };
        let Some((_, state)) = self.of.filter(|o| o.0 == field.id) else { return (Some(self.show(field)), String::new()) };
        let mut written = String::new();
        if let Some(s) = said.filter(|s| s.turn == self.turn && state == State::Writes) {
            if s.seen != self.seen {
                written = change(&self.text, &s.text);
                (self.seen, self.text, self.rest) = (s.seen, s.text, 0.0);
            }
            if s.done || s.closed {
                let (state, entry) = if s.done { (State::Done, Entry::Done) } else { (State::Closed, Entry::Closed) };
                written.push(entry.mark());
                (self.of, self.rest) = (Some((field.id, state)), 0.0);
                return (None, written);
            }
        }
        if self.had != field.text {
            self.had.clone_from(&field.text);
            self.rest = 0.0;
        } else if written.is_empty() {
            self.rest += seconds;
        }
        let order = match state {
            _ if self.rest < SETTLED => None,
            // (what was written was not good enough: it goes on)
            State::Done => Some(self.show(field)),
            State::Writes if self.text != field.text => {
                self.text.clone_from(&field.text);
                Some(Order::Correct { turn: self.turn, text: field.text.clone(), seen: self.seen })
            }
            _ => None,
        };
        (order, written)
    }

    fn show(&mut self, field: &Field) -> Order {
        self.turn += 1;
        (self.of, self.seen, self.rest) = (Some((field.id, State::Writes)), 0, 0.0);
        self.text.clone_from(&field.text);
        self.had.clone_from(&field.text);
        Order::Show { turn: self.turn, text: field.text.clone(), most: field.most, kind: field.kind }
    }
}

/// How far everything has to go up so that a keyboard, whose upper edge is at `bottom`, does not cover
/// what matters: the first of `all` (each from where to where it reaches down), and the others one
/// after the other as far as there is room for them, too. Nothing of that goes higher than `top`. If
/// there is still room, `rim` stays free between them and the keyboard.
pub fn lift(all: &[[f32; 2]], rim: f32, top: f32, bottom: f32) -> f32 {
    let Some((&first, others)) = all.split_first() else { return 0.0 };
    let with = others.iter().fold(first, |a, b| {
        let both = [a[0].min(b[0]), a[1].max(b[1])];
        if both[1] - both[0] <= bottom - top { both } else { a }
    });
    (with[1] + rim - bottom).min(with[0] - top).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field, and the system's side of it, as the view in the app has it.
    struct Pair {
        keyboard: Keyboard,
        field: Option<Field>,
        view: Said,
        new: bool,
        /// The field takes no letter like this.
        refuses: char,
    }

    impl Pair {
        fn new(text: &str) -> Pair {
            let field = Field { id: 1, text: text.into(), ..Field::default() };
            let mut p = Pair { keyboard: Keyboard::default(), field: Some(field), view: Said::default(), new: false, refuses: '#' };
            p.pass(1);
            p
        }

        fn write(&mut self, text: &str) {
            (self.view.text, self.new) = (text.into(), true);
            self.view.seen += 1;
        }

        fn pass(&mut self, pictures: usize) {
            for _ in 0..pictures {
                let said = std::mem::take(&mut self.new).then(|| self.view.clone());
                let (order, written) = self.keyboard.step(self.field.as_ref(), said, 0.1);
                self.new |= order.is_some();
                match order {
                    Some(Order::Show { turn, text, .. }) => self.view = Said { turn, text, covered: 500, ..Said::default() },
                    Some(Order::Correct { turn, text, seen }) if turn == self.view.turn && seen == self.view.seen => self.view.text = text,
                    Some(Order::Hide) => self.view.covered = 0,
                    _ => {}
                }
                for p in pieces(&written) {
                    let Some(f) = &mut self.field else { continue };
                    match p {
                        EventKind::Text(t) => f.text.extend(t.chars().filter(|c| *c != self.refuses)),
                        EventKind::Entry(Entry::Erase) => _ = f.text.pop(),
                        EventKind::Entry(Entry::Done | Entry::Closed) => self.field = None,
                        _ => {}
                    }
                }
            }
        }

        fn text(&self) -> &str {
            self.field.as_ref().map_or("(left)", |f| &f.text)
        }
    }

    #[test]
    fn only_the_end_changes() {
        let plain = |a: &str, b: &str| {
            let all = change(a, b);
            (all.chars().filter(|c| *c == Entry::Erase.mark()).count(), all.trim_start_matches(|c| MARKS.iter().any(|m| m.0 == c)).to_string())
        };
        assert_eq!(change("ab", "ab"), "");
        assert_eq!(plain("", "Ä"), (0, "Ä".into()));
        assert_eq!(plain("Hau", "Haus"), (0, "s".into()));
        assert_eq!(plain("Haus", "Hau"), (1, "".into()));
        // a correction of a word, in letters of several bytes
        assert_eq!(plain("Grüsse an я", "Grüße an я"), (8, "ße an я".into()));
        assert_eq!(plain("中文", "中国"), (1, "国".into()));
        assert_eq!(change("", "a").chars().next(), Some(Entry::End.mark()));
    }

    #[test]
    fn marks_come_out_again_and_control_characters_do_not() {
        let all = format!("{}ab\u{3}c{}", change("x", "yz"), Entry::Done.mark());
        let kinds = [
            EventKind::Entry(Entry::End),
            EventKind::Entry(Entry::Erase),
            EventKind::Text("yzabc".into()),
            EventKind::Entry(Entry::Done),
        ];
        assert_eq!(pieces(&all), kinds);
        for (n, m) in MARKS.iter().enumerate() {
            assert_eq!((m.1 as usize, m.1.mark()), (n, m.0));
        }
    }

    #[test]
    fn what_the_system_says() {
        let said = Said { turn: 3, seen: 12, done: true, closed: false, covered: 540, text: "one\ntwo".into() };
        assert_eq!(Said::read("3 12 1 0 540\none\ntwo"), Some(said));
        assert_eq!(Said::read("3 12 1 0 -1\n").unwrap().covered, 0);
        for wrong in ["", "3 12 1 0 540", "3 12 1 0\n", "a 12 1 0 5\n", "1 2 3 4 5 6\n"] {
            assert_eq!(Said::read(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn a_field_gets_what_was_written() {
        let mut p = Pair::new("Haus");
        assert_eq!((p.view.text.as_str(), p.keyboard.is_busy()), ("Haus", true));
        p.write("Hausa");
        p.write("Hausan");
        p.pass(1);
        assert_eq!(p.text(), "Hausan");
        // a word from before is corrected, and more is written while the field is still at it
        p.write("Häuser");
        p.pass(1);
        p.write("Häuser 中");
        p.pass(1);
        assert_eq!(p.text(), "Häuser 中");
        p.write("Häuser");
        p.view.done = true;
        p.pass(1);
        assert_eq!(p.text(), "(left)");
        p.pass(2);
        assert!(!p.keyboard.is_busy(), "{:?}", p.keyboard);
    }

    #[test]
    fn the_system_hears_what_a_field_did_not_take() {
        let mut p = Pair::new("");
        p.write("a#b");
        p.pass(1);
        assert_eq!((p.text(), p.view.text.as_str()), ("ab", "a#b"));
        p.pass(5);
        assert_eq!(p.view.text, "ab");
        // the keys of a real keyboard go into the field and not through the system's text
        p.field.as_mut().unwrap().text.push('c');
        p.pass(5);
        assert_eq!(p.view.text, "abc");
        p.write("abcd");
        p.pass(1);
        assert_eq!(p.text(), "abcd");
        // nobody writes: nothing is said
        let (order, written) = p.keyboard.step(p.field.as_ref(), None, 10.0);
        assert_eq!((order, written.as_str()), (None, ""));
    }

    #[test]
    fn a_correction_never_takes_away_what_came_after_it() {
        let mut p = Pair::new("");
        p.write("#");
        p.pass(3);
        // the field asks for a correction at the very moment something else is written
        let (order, _) = p.keyboard.step(p.field.as_ref(), None, 1.0);
        assert!(matches!(order, Some(Order::Correct { seen: 1, .. })), "{order:?}");
        p.write("#x");
        p.pass(8);
        assert_eq!((p.text(), p.view.text.as_str()), ("x", "x"));
    }

    #[test]
    fn another_field_begins_anew_and_old_letters_do_not_reach_it() {
        let mut p = Pair::new("one");
        p.write("one more");
        p.field = Some(Field { id: 2, text: "two".into(), ..Field::default() });
        p.pass(3);
        assert_eq!((p.text(), p.view.text.as_str(), p.view.turn), ("two", "two", 2));
    }

    #[test]
    fn put_away_it_stays_away() {
        let mut p = Pair::new("one");
        p.view.closed = true;
        p.new = true;
        let field = p.field.clone();
        p.pass(1);
        assert_eq!(p.text(), "(left)");
        p.pass(1);
        // somebody who does not listen gets it once more only when they ask again
        p.field = field.clone();
        p.pass(20);
        assert_eq!(p.view.turn, 2, "it was left, so this is a new wish");
        let mut p = Pair::new("one");
        for n in 0..30 {
            let said = (n == 0).then(|| Said { closed: true, ..p.view.clone() });
            assert_eq!(p.keyboard.step(field.as_ref(), said, 0.1).0, None);
        }
        // but a line that was refused is written on
        let mut p = Pair::new("one");
        let said = Said { done: true, ..p.view.clone() };
        assert_eq!(p.keyboard.step(field.as_ref(), Some(said), 0.1).0, None);
        let orders: Vec<Order> = (0..5).filter_map(|_| p.keyboard.step(field.as_ref(), None, 0.1).0).collect();
        assert!(matches!(orders[..], [Order::Show { turn: 2, .. }]), "{orders:?}");
    }

    #[test]
    fn everything_goes_up_only_as_far_as_it_must() {
        // a field above the keyboard stays where it is
        assert_eq!(lift(&[[100.0, 160.0]], 0.0, 0.0, 540.0), 0.0);
        assert_eq!(lift(&[[900.0, 960.0]], 0.0, 0.0, 540.0), 420.0);
        // with its button, if both have room
        assert_eq!(lift(&[[700.0, 760.0], [900.0, 1000.0]], 0.0, 0.0, 540.0), 460.0);
        assert_eq!(lift(&[[300.0, 360.0], [900.0, 1000.0]], 0.0, 0.0, 540.0), 0.0);
        // its label is not pushed out at the top
        assert_eq!(lift(&[[600.0, 660.0], [150.0, 180.0], [700.0, 1060.0]], 0.0, 0.0, 540.0), 120.0);
        // some air below it, but not at the cost of what has to be seen
        assert_eq!(lift(&[[900.0, 960.0]], 20.0, 0.0, 540.0), 440.0);
        assert_eq!(lift(&[[600.0, 660.0], [610.0, 1135.0]], 20.0, 0.0, 540.0), 600.0);
        assert_eq!(lift(&[], 0.0, 0.0, 540.0), 0.0);
        assert_eq!(lift(&[[0.0, 700.0]], 0.0, 0.0, 540.0), 0.0);
    }
}
