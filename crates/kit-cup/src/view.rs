// SPDX-License-Identifier: MIT OR Apache-2.0

//! All that is worked out about a cup in one piece, for whoever draws it and does not run this code
//! themselves: a page in a browser, or another language.

use crate::{
    Cup, No, Part, Phase, Place, Row, Stand, Who,
    board::{Board, Shape, Title},
};
use serde::{Deserialize, Serialize};

/// A duel as it is seen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seen {
    pub no: No,
    pub part: Part,
    pub title: Title,
    /// Who the sides are, and how it ended.
    pub stand: Stand,
    /// Games won by each side.
    pub score: [u8; 2],
    /// Where a side comes from that is not known yet: a duel, and whether as its winner.
    pub from: [Option<(No, bool)>; 2],
    /// Can go on now.
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct View {
    pub phase: Phase,
    /// Duels that are played, and all of them.
    pub progress: (usize, usize),
    /// All that are really played.
    pub duels: Vec<Seen>,
    pub tables: Vec<(Part, Vec<Row>)>,
    pub board: Board,
    /// As soon as it is over, the best first.
    pub places: Vec<Place>,
    pub waiting: Vec<Who>,
}

/// What a server serves: the text of a [`Cup`] and beside it, under `seen`, what is worked out about
/// it. Whoever runs this code reads it as a [`Cup`] and does without the second part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Page {
    #[serde(flatten)]
    pub cup: Cup,
    pub seen: View,
}

impl Cup {
    /// The cup as this person may see it ([`Cup::hidden`]), or as anybody may.
    pub fn page(&self, who: Option<Who>, shape: Shape, now: i64) -> Page {
        Page { cup: self.hidden(who), seen: self.view(shape, now) }
    }

    pub fn view(&self, shape: Shape, now: i64) -> View {
        let ready = self.ready();
        let seen = |no: No| {
            let d = self.duel(no)?;
            let from = [0, 1].map(|s| self.comes_from(no, s));
            Some(Seen { no, part: d.part, title: self.title(no), stand: self.now(no), score: d.score(), from, ready: ready.contains(&no) })
        };
        let mut parts = self.groups();
        parts.extend(self.duels.iter().any(|d| d.part == Part::Swiss).then_some(Part::Swiss));
        View {
            phase: self.phase(now),
            progress: self.progress(),
            duels: self.real().into_iter().filter_map(seen).collect(),
            tables: parts.into_iter().map(|p| (p, self.table(p))).collect(),
            board: self.board(shape),
            places: if self.is_over() { self.places() } else { Vec::new() },
            waiting: self.waiting(),
        }
    }
}
