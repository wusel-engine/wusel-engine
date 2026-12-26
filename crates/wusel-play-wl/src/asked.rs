// SPDX-License-Identifier: GPL-3.0-or-later

//! What the script of a map or of a mode asks somebody: a window with the answers. It opens by
//! itself and stays until there is an answer; its first button only folds it.

use crate::act::{Act, Topic};
use crate::ask::Ask;
use crate::node::*;
use crate::pages::Page;
use crate::seat::{Around, Place};

/// A question of the match, with a few answers to choose from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// No other question has it.
    pub id: u64,
    /// Who asks; empty: nobody special.
    pub who: String,
    pub text: String,
    pub answers: Vec<String>,
    /// Seconds that are left for it.
    pub left: Option<u32>,
}

/// A question is not answered sooner after it came: the click was meant for something else.
const TOO_SOON: f64 = 0.5;

const WIDTH: f32 = 340.0;

/// What a seat remembers of it.
#[derive(Default)]
pub struct Asking {
    /// The question whose window was opened, and when.
    open: Option<(u64, f64)>,
    /// The match may not know the answer yet.
    answered: Option<u64>,
}

/// What this seat has to answer now. Who only watches is asked nothing.
fn question<'a>(place: &Place, a: Around<'a>) -> Option<&'a Asked> {
    let player = place.seat.player.filter(|_| !a.mode.watches)?;
    a.client.asked(player).filter(|q| place.asking.answered != Some(q.id))
}

pub fn page(ask: &Ask) -> Option<Page> {
    let q = ask.client.asked(ask.player?)?;
    let mut lines = vec![wrapped(&q.text, WIDTH).wide()];
    if let Some(left) = q.left {
        let time = format!("{}:{:02}", left / 60, left % 60);
        lines.push(row(0.0, vec![spring(), text(time), spring()]).wide());
    }
    for (n, answer) in (0u8..).zip(&q.answers) {
        // (as large as the other buttons with words, and higher if there is more to say)
        let words = wrapped(answer, WIDTH - 20.0).aligned(0.5).wide();
        let button = Node::new(Kind::Button { color: Some(LIGHT), down: false }).least(WIDTH, 30.0).with(vec![words]);
        lines.push(button.wide().act(Act::Answer { question: q.id, choice: n }));
    }
    Some(Page { title: q.who.clone(), node: column(8.0, lines), behind: None })
}

/// With every picture: opens the window of a new question and closes that of an old one.
pub fn follow(place: &mut Place, a: Around) {
    let now = question(place, a).map(|q| q.id);
    if place.asking.open.map(|o| o.0) == now {
        return;
    }
    let old: Vec<u32> = place.windows.iter().filter(|w| w.topic == Topic::Asked).map(|w| w.id).collect();
    old.into_iter().for_each(|id| place.close(id));
    place.asking.open = now.map(|id| (id, a.clock));
    if now.is_some() {
        place.open(a, Topic::Asked);
        // (the pointer stays where it is: nobody knows what it is about to do)
        place.first = None;
    }
}

/// Whether this answer counts.
pub fn answer(place: &mut Place, a: Around, id: u64) -> bool {
    let counts = place.asking.open.is_some_and(|o| o.0 == id && a.clock - o.1 >= TOO_SOON) && question(place, a).is_some();
    if counts {
        place.asking.answered = Some(id);
    }
    counts
}

/// Another state: its questions are new ones.
pub fn reset(place: &mut Place) {
    place.asking = Asking::default();
    place.windows.retain(|w| w.topic != Topic::Asked);
}
