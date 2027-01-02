// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is to see and to press. `D` is the deed: what the game does when something is pressed.

use crate::icon::Icon;
use std::rc::Rc;
use wusel_ui::draw::{Color, Pic};
use wusel_ui::node::Id;

pub type Words = Rc<str>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Picture {
    Icon(Icon),
    /// One of the game's, and how many times as wide as high it is.
    Game(Pic, f32),
}

impl From<Icon> for Picture {
    fn from(i: Icon) -> Picture {
        Picture::Icon(i)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button<D> {
    /// Nothing: it is only there to be read.
    pub deed: Option<D>,
    pub text: Words,
    pub picture: Option<Picture>,
    /// In its upper corner.
    pub number: Words,
    /// It is what counts now.
    pub on: bool,
    /// Not possible now.
    pub dim: bool,
    /// Held down, it does it again and again.
    pub repeats: bool,
}

impl<D> Button<D> {
    pub fn new(deed: D, text: impl Into<Words>, picture: impl Into<Picture>) -> Button<D> {
        Button { deed: Some(deed), text: text.into(), picture: Some(picture.into()), number: "".into(), on: false, dim: false, repeats: false }
    }

    /// Without a picture.
    pub fn plain(deed: D, text: impl Into<Words>) -> Button<D> {
        Button { deed: Some(deed), text: text.into(), picture: None, number: "".into(), on: false, dim: false, repeats: false }
    }

    pub fn on(self, on: bool) -> Self {
        Button { on, ..self }
    }

    pub fn dim(self, dim: bool) -> Self {
        Button { dim, ..self }
    }

    pub fn number(self, number: impl Into<Words>) -> Self {
        Button { number: number.into(), ..self }
    }

    pub fn repeats(self) -> Self {
        Button { repeats: true, ..self }
    }
}

/// A line about one thing: what it is, how many there are, and how many there are to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Row<D> {
    pub picture: Option<Picture>,
    pub name: Words,
    /// Below the name.
    pub value: Words,
    /// The buttons beside `wanted`.
    pub less: Option<D>,
    pub more: Option<D>,
    pub wanted: Words,
    /// Pressing `wanted` itself.
    pub exact: Option<D>,
    /// Pressing the rest of the line.
    pub deed: Option<D>,
    pub on: bool,
}

impl<D> Row<D> {
    pub fn new(name: impl Into<Words>) -> Row<D> {
        Row {
            picture: None,
            name: name.into(),
            value: "".into(),
            less: None,
            more: None,
            wanted: "".into(),
            exact: None,
            deed: None,
            on: false,
        }
    }

    pub fn steps(&self) -> bool {
        self.less.is_some() || self.more.is_some() || !self.wanted.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub color: Color,
    pub name: Words,
    /// At equal distances, from the beginning until now.
    pub points: Vec<f32>,
}

/// What a window has below each other.
#[derive(Clone, Debug, PartialEq)]
pub enum Block<D> {
    Title(Words),
    Text(Words),
    /// Pictures with their names, four side by side.
    Tiles(Vec<Button<D>>),
    /// Buttons as wide as their words, one after the other.
    Choices(Vec<Button<D>>),
    /// In two columns where there is room.
    Rows(Vec<Row<D>>),
    /// The highest number at its upper edge, and what the two ends are.
    Graph { curves: Vec<Curve>, most: Words, ends: [Words; 2] },
}

/// A piece of the line at a window's lower edge.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Words(Words),
    Picture(Picture),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window<D> {
    /// How far it was scrolled is kept under this name.
    pub name: Id,
    /// Above the tabs; nothing if they say it all.
    pub title: Words,
    /// A button beside the title leads back to where one came from.
    pub back: Option<D>,
    pub tabs: Vec<Button<D>>,
    pub blocks: Vec<Block<D>>,
    pub foot: Vec<Bit>,
    /// Always in sight below what scrolls.
    pub keys: Vec<Button<D>>,
}

impl<D> Window<D> {
    pub fn new(name: Id) -> Window<D> {
        Window { name, title: "".into(), back: None, tabs: Vec::new(), blocks: Vec::new(), foot: Vec::new(), keys: Vec::new() }
    }
}

/// For who or what is selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Card<D> {
    pub title: Words,
    /// How whole it is, 0 to 1.
    pub health: Option<f32>,
    pub buttons: Vec<Button<D>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page<D> {
    /// The strip at the upper edge.
    pub counts: Vec<(Picture, Words)>,
    /// The number of each is its `number`.
    pub groups: Vec<Button<D>>,
    /// Opens all groups, if there is no room for them.
    pub all_groups: Option<Button<D>>,
    /// Two small buttons over those for the thumb.
    pub corner: Vec<Button<D>>,
    pub thumbs: Vec<Button<D>>,
    /// What cannot wait, in the middle of the upper edge.
    pub news: Vec<Button<D>>,
    pub map: bool,
    pub card: Option<Card<D>>,
    /// The card is not seen while it is open.
    pub window: Option<Window<D>>,
}

impl<D> Default for Page<D> {
    fn default() -> Self {
        Page {
            counts: Vec::new(),
            groups: Vec::new(),
            all_groups: None,
            corner: Vec::new(),
            thumbs: Vec::new(),
            news: Vec::new(),
            map: true,
            card: None,
            window: None,
        }
    }
}
