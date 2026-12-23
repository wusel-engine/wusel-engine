// SPDX-License-Identifier: GPL-3.0-or-later

//! What is remembered of an open window; what is in it is made anew for every
//! picture, see [`crate::pages`].

use crate::act::{Act, Draft, Subject, Topic};
use crate::art::Rect;
use crate::node::{Placed, Scroller};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Window {
    pub id: u32,
    pub topic: Topic,
    /// Left and top in the view, in pixels of the interface. Nothing: it has no
    /// place yet.
    pub at: Option<[f32; 2]>,
    pub tab: usize,
    pub scroll: Scroller,
    /// What is chosen in it, by number.
    pub marks: BTreeSet<u32>,
    /// A number whose meaning depends on the window.
    pub value: i32,
    pub subject: Option<Subject>,
    pub draft: Option<Box<Draft>>,
    /// Only its title.
    pub minimal: bool,
    /// Stays open when others close.
    pub pinned: bool,
}

impl Window {
    pub fn new(id: u32, topic: Topic) -> Window {
        Window {
            id,
            topic,
            at: None,
            tab: 0,
            scroll: Scroller::default(),
            marks: BTreeSet::new(),
            value: 0,
            subject: None,
            draft: None,
            minimal: false,
            pinned: false,
        }
    }

    /// Opens another one that belongs to it.
    pub fn child(&self, topic: Topic) -> Act {
        Act::Open(topic)
    }
}

/// A window as it is on the screen, for the pointer.
#[derive(Clone, Debug)]
pub struct Seen {
    pub id: u32,
    pub title: String,
    pub behind: Option<crate::art::Image>,
    /// With its frame, in pixels of the interface.
    pub rect: Rect,
    /// Left and top of the content, and how large a pixel of it is.
    pub inner: [f32; 2],
    pub k: f32,
    pub items: Vec<Placed>,
    pub scroll: Scroller,
    pub framed: bool,
    pub minimal: bool,
    pub pinned: bool,
}
