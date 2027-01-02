//! A page as a tree of plain data. The application makes a new tree whenever
//! what it shows has changed; focus, scrolling and typing are kept by `Ui`
//! under the ids.
//!
//! ```
//! use wusel_ui::node::*;
//! let sound = 0.8;
//! let page = column(vec![
//!     title("Options"),
//!     setting("music", "Music", slider(sound, 0.0, 1.0, 0.05)).help("How loud the music is."),
//!     button("done", "Done"),
//! ]);
//! assert_eq!(page.kids.len(), 3);
//! ```

use crate::{
    draw::{Color, Pic},
    geom::{DIRS, Dir, Rect, Sides},
    scene::Scene,
    theme::{Plate, Role},
};
use std::rc::Rc;
use wusel_input::{action::Action, icon::Icon, kind::PadKind};

/// The name of a thing, as a number.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub u64);

pub const fn id(name: &str) -> Id {
    let (b, mut h, mut i) = (name.as_bytes(), 0xcbf2_9ce4_8422_2325u64, 0);
    while i < b.len() {
        h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3);
        i += 1;
    }
    Id(h)
}

impl Id {
    pub const NONE: Id = Id(0);

    /// The n-th thing of this name.
    pub const fn at(self, n: usize) -> Id {
        let h = (self.0 ^ (n as u64).wrapping_add(0x9e37_79b9_7f4a_7c15)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        Id(h ^ (h >> 31))
    }

    pub fn is_none(self) -> bool {
        self == Id::NONE
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Id {
        id(s)
    }
}

/// A width or height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Len {
    /// As much as what is inside needs.
    #[default]
    Fit,
    Units(f32),
    /// A share of what the others leave.
    Fill(f32),
    /// A part of what there is.
    Part(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    /// Across: as large as the container. Along: as `Start`.
    Stretch,
    /// Along: the first at the beginning, the last at the end.
    Between,
}

/// The colour of a text or sign.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tone {
    /// What the box it stands in says.
    #[default]
    Ink,
    Note,
    Accent,
    Good,
    Warn,
    /// A person's colour.
    Seat(usize),
    Is(Color),
}

/// Small pictures every theme needs; drawn by the toolkit itself in the
/// colour of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Left,
    Right,
    Up,
    Down,
    Check,
    Cross,
    Plus,
    Search,
    Keyboard,
    Delete,
    Shift,
    Space,
    Lock,
    Gear,
    Person,
    Computer,
    Pad,
    Mouse,
    Touch,
    Globe,
    Dice,
    Flag,
    Star,
    Pointer,
    // of the map editor
    Brush,
    Mountain,
    Tree,
    Gem,
    House,
    Area,
    Frame,
    Undo,
    Redo,
    Layers,
    Play,
    Menu,
    Save,
    Rubber,
    Dropper,
    Move,
    Mirror,
    Turn,
    /// Not ready yet.
    Wait,
    /// Nobody is there now.
    Moon,
    /// From one thing to what comes of it. (Left and right are buttons, and look like them.)
    Leads,
    // of whoever watches
    /// A step to an earlier moment: `Play` in the mirror.
    Earlier,
    /// To an earlier moment.
    Before,
    Slower,
    Pause,
    Faster,
    /// To a later moment.
    After,
    Eye,
    /// How strong somebody is: one, two or three marks, in colours of their own.
    Easy,
    Fair,
    Hard,
    /// A computer player of old: grey.
    Classic,
    /// Help.
    Ask,
    Heart,
    /// One thing for another.
    Swap,
    /// Where people talk with each other: a speech bubble.
    Talk,
    /// All of it is won: a wreath, open at the top.
    Laurel,
    /// Still being tried out: a flask.
    Trial,
    /// Something to watch: a strip of film.
    Film,
    /// A window becomes larger, or smaller: two arrows away from each other, or to each other.
    Larger,
    Smaller,
    /// How numbers went: two curves over their axes.
    Curves,
    /// Somebody is ready, or not yet: a green field with a tick, a red one with a cross.
    Ready,
    Unready,
    /// Two sheets: this one once more.
    Copy,
    /// A clipboard with an arrow into it.
    Paste,
    /// A loudspeaker that is heard, or not.
    Loud,
    Mute,
}

impl Sign {
    /// The colour of a sign that is not painted like the letters around it.
    pub fn color(self) -> Option<[u8; 3]> {
        match self {
            Sign::Easy => Some([246, 206, 52]),
            Sign::Fair => Some([240, 138, 32]),
            Sign::Hard => Some([214, 44, 36]),
            Sign::Classic => Some([158, 154, 148]),
            Sign::Ready => Some([104, 204, 72]),
            Sign::Unready => Some([232, 78, 60]),
            _ => None,
        }
    }
}

/// With their names in a skin (`sign.check`).
pub const SIGNS: [(Sign, &str); 72] = [
    (Sign::Ready, "ready"),
    (Sign::Unready, "unready"),
    (Sign::Curves, "curves"),
    (Sign::Trial, "trial"),
    (Sign::Film, "film"),
    (Sign::Laurel, "laurel"),
    (Sign::Ask, "ask"),
    (Sign::Heart, "heart"),
    (Sign::Swap, "swap"),
    (Sign::Talk, "talk"),
    (Sign::Leads, "leads"),
    (Sign::Easy, "easy"),
    (Sign::Fair, "fair"),
    (Sign::Hard, "hard"),
    (Sign::Classic, "classic"),
    (Sign::Wait, "wait"),
    (Sign::Moon, "moon"),
    (Sign::Left, "left"),
    (Sign::Right, "right"),
    (Sign::Up, "up"),
    (Sign::Down, "down"),
    (Sign::Check, "check"),
    (Sign::Cross, "cross"),
    (Sign::Plus, "plus"),
    (Sign::Search, "search"),
    (Sign::Keyboard, "keyboard"),
    (Sign::Delete, "delete"),
    (Sign::Shift, "shift"),
    (Sign::Space, "space"),
    (Sign::Lock, "lock"),
    (Sign::Gear, "gear"),
    (Sign::Person, "person"),
    (Sign::Computer, "computer"),
    (Sign::Pad, "pad"),
    (Sign::Mouse, "mouse"),
    (Sign::Touch, "touch"),
    (Sign::Globe, "globe"),
    (Sign::Dice, "dice"),
    (Sign::Flag, "flag"),
    (Sign::Star, "star"),
    (Sign::Pointer, "pointer"),
    (Sign::Brush, "brush"),
    (Sign::Mountain, "mountain"),
    (Sign::Tree, "tree"),
    (Sign::Gem, "gem"),
    (Sign::House, "house"),
    (Sign::Area, "area"),
    (Sign::Frame, "frame"),
    (Sign::Undo, "undo"),
    (Sign::Redo, "redo"),
    (Sign::Layers, "layers"),
    (Sign::Play, "play"),
    (Sign::Menu, "menu"),
    (Sign::Save, "save"),
    (Sign::Rubber, "rubber"),
    (Sign::Dropper, "dropper"),
    (Sign::Move, "move"),
    (Sign::Mirror, "mirror"),
    (Sign::Turn, "turn"),
    (Sign::Earlier, "earlier"),
    (Sign::Before, "before"),
    (Sign::Slower, "slower"),
    (Sign::Pause, "pause"),
    (Sign::Faster, "faster"),
    (Sign::After, "after"),
    (Sign::Eye, "eye"),
    (Sign::Copy, "copy"),
    (Sign::Paste, "paste"),
    (Sign::Loud, "loud"),
    (Sign::Mute, "mute"),
    (Sign::Larger, "larger"),
    (Sign::Smaller, "smaller"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub text: Rc<str>,
    /// `*like this*` is emphasised; `\*` is a star.
    pub rich: bool,
    pub role: Role,
    pub tone: Tone,
    /// 0 left, 0.5 in the middle, 1 right.
    pub align: f32,
    /// At most so many lines, 0: as many as needed. What still does not fit
    /// at the smallest size moves past.
    pub lines: u16,
    /// So many times as large as others of its role: for what somebody reads at leisure.
    pub times: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// Cut off what is too much.
    Cover,
    Whole,
    /// The same without the empty corners around the land of a slanted map.
    Land,
}

/// A window on thousands of rows. Rows and cards are made when they come
/// into view.
#[derive(Clone)]
pub struct Rows {
    pub count: usize,
    pub row: Rc<dyn Fn(usize) -> Node>,
    /// Height of a row in units; at least a finger's width where there is
    /// touch.
    pub row_h: f32,
    /// Cards next to each other: none narrower than this. 0: one per row.
    pub card_w: f32,
    /// First letters and where they begin (`letters`): a strip at the side,
    /// and "page down" goes to the next letter.
    pub letters: Rc<[(char, usize)]>,
    pub chosen: Option<usize>,
    /// The name of each row, if it has one: it stands in the events.
    pub ids: Rc<[Id]>,
    /// The room of its bar stays free also where all of it can be seen: titles above it stay over their columns.
    pub steady: bool,
    /// Exactly as high as `row_h`: whoever sets this has seen to it that a finger still finds them.
    pub dense: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    pub title: Rc<str>,
    pub w: Len,
    /// Units.
    pub least: f32,
    pub align: f32,
    /// Columns with the highest number are left out first when there is not
    /// enough room; 0: always there.
    pub drop: u8,
    /// Only for the first one: where there is no room beside those that are always there, it stands
    /// on a line of its own above them.
    pub above: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stop {
    pub pic: Option<Pic>,
    pub title: Rc<str>,
    pub note: Rc<str>,
}

/// Free places on a large picture or on whatever is behind the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Places {
    pub pic: Option<Pic>,
    /// Size of the whole in units; `None`: as large as the window on it.
    pub size: Option<(f32, f32)>,
    /// Of each child: where on the whole (0 to 1) …
    pub at: Vec<(f32, f32)>,
    /// … and which point of the child lies there.
    pub pin: (f32, f32),
    /// Push children apart that would cover each other.
    pub spread: bool,
    /// Of each child that has some: what else on the whole is pressed like the button in it.
    pub areas: Vec<Rc<[(f32, f32)]>>,
}

/// Things on a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub scene: Rc<Scene>,
    pub layout: usize,
    /// Of each child: the name of its place or box. `.at(1)` of a place: where
    /// it `shows` a picture.
    pub at: Vec<Id>,
}

/// Curves over the same time. Places are 0 to 1, to the right and up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    /// The last ones are drawn over the others.
    pub curves: Vec<Curve>,
    /// Lines of the grid and what is written at the left of them.
    pub up: Vec<(f32, Rc<str>)>,
    /// And below them.
    pub along: Vec<(f32, Rc<str>)>,
    /// Moments with a line of their own and a word above it.
    pub marks: Vec<(f32, Rc<str>)>,
    /// The moment somebody looks at: a line, and a dot on every curve.
    pub at: Option<f32>,
    /// People choose that moment (it needs an id): the event is `What::Point`, as of a `Plot`.
    pub reads: bool,
    /// Shares of a whole: every curve is filled down to the one before it, the first one down to the
    /// bottom. All have their points at the same times, and their discs in the middle of what they fill.
    pub filled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Curve {
    pub color: Color,
    /// A few letters in the disc at its end.
    pub text: Rc<str>,
    /// Beside that disc, where those of all curves have room.
    pub name: Rc<str>,
    pub points: Vec<(f32, f32)>,
    /// It stands out from the others.
    pub strong: bool,
}

impl Curve {
    /// How high it is there, if it goes that far.
    pub fn height_at(&self, x: f32) -> Option<f32> {
        let i = self.points.partition_point(|p| p.0 < x);
        // (a last place that is a hair further to the left is the same one)
        let b = self.points.get(i).or_else(|| self.points.last().filter(|p| x - p.0 < 1e-4))?;
        if i == 0 {
            return (b.0 - x < 1e-4).then_some(b.1);
        }
        let a = self.points[i - 1];
        let part = if b.0 > a.0 { ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 1.0 };
        Some(a.1 + (b.1 - a.1) * part)
    }
}

impl Chart {
    /// The next moment there is a number for, to the right or left.
    pub fn next(&self, x: f32, right: bool) -> Option<f32> {
        let all = self.curves.iter().flat_map(|c| &c.points).map(|p| p.0);
        if right { all.filter(|p| *p > x + 1e-4).reduce(f32::min) } else { all.filter(|p| *p < x - 1e-4).reduce(f32::max) }
    }
}

/// A picture people point at, such as a map: with fields and discs on it.
/// Everything is a part of the picture, 0 to 1 to the right and down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plot {
    pub pic: Option<Pic>,
    /// Width by height; it is always seen whole. 0: 4 by 3.
    pub ratio: f32,
    pub fields: Vec<Field>,
    pub discs: Vec<Mark>,
    /// What somebody has drawn on it by hand, from place to place.
    pub strokes: Vec<Vec<(f32, f32)>>,
    /// Instead of all this lines that somebody writes. They take the whole room, and `What::Point`
    /// says where in it; `Ui::lines_spot` makes a line of that.
    pub lines: Option<Rc<Lines>>,
}

/// What a piece of a script is, for its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shade {
    #[default]
    Plain,
    Keyword,
    /// A word that means something here.
    Known,
    Text,
    Number,
    Sign,
    Remark,
}

/// The part of a long text that is seen: letters in cells of one width (`text::cells`), with the
/// font called [`MONO`] and that of the page for all it does not have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines {
    pub rows: Vec<Written>,
    /// Row and cell of the caret, if somebody writes.
    pub caret: Option<(usize, usize)>,
    /// The first line that is seen, and how many there are.
    pub first: usize,
    pub all: usize,
    pub popup: Option<Popup>,
}

/// A short list over the lines, such as words that may be written at the caret.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Popup {
    /// Its left upper corner.
    pub row: usize,
    pub cell: usize,
    pub wide: usize,
    /// Each with a note at the right side.
    pub all: Vec<(Rc<str>, Rc<str>, Shade)>,
    pub chosen: Option<usize>,
}

impl Popup {
    /// Which of them is at a row and cell.
    pub fn at(&self, (row, cell): (usize, usize)) -> Option<usize> {
        let n = row.checked_sub(self.row)?;
        (n < self.all.len() && (self.cell..self.cell + self.wide).contains(&cell)).then_some(n)
    }
}

/// One of them. Cells are counted from the left edge of what is seen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    /// Beside it; 0: none.
    pub number: usize,
    /// Where each begins.
    pub pieces: Vec<(usize, Rc<str>, Shade)>,
    pub marked: Option<(usize, usize)>,
    /// What somebody looks for.
    pub found: Vec<(usize, usize)>,
    /// Mistakes, and what is only good to know (`false`).
    pub wrong: Vec<(usize, usize, bool)>,
    /// The caret is in it.
    pub is_here: bool,
}

/// The font for texts in cells.
pub const MONO: &str = "Mono";

/// Four corners, one after the other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Field {
    pub corners: [(f32, f32); 4],
    pub color: Color,
    pub text: Rc<str>,
    pub chosen: bool,
    /// Its corners can be taken.
    pub handles: bool,
    /// Only its edge: what somebody sees of it.
    pub hollow: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mark {
    pub at: (f32, f32),
    pub color: Color,
    pub text: Rc<str>,
    pub chosen: bool,
    /// Something is wrong with it.
    pub wrong: bool,
}

#[derive(Clone)]
pub enum Kind {
    /// `turns`: becomes a column where its children do not fit.
    Row { turns: bool },
    Column,
    /// On top of each other, each at its `anchor`.
    Stack,
    /// As many columns as fit, none narrower than `least`, at most `most`. `even`: also where
    /// there is nothing to stand in them, so that grids below each other have the same.
    Grid { least: f32, most: usize, even: bool },
    /// As in a newspaper: from top to bottom, then on in the next column; as many of them as make
    /// all of it lowest, none narrower than `least`.
    Flow { least: f32, most: usize },
    /// A window that moves over its only child.
    Scroll { across: bool },
    Text(Text),
    Picture { pic: Pic, fit: Fit, tint: Tone, radius: f32 },
    Sign(Sign, Tone),
    Space,
    Progress(f32),
    /// So many of so few that each has a mark of its own; where they have no room it is a
    /// `Progress`.
    Steps { done: u16, of: u16 },
    /// `Chart::reads`: the event is `What::Point`.
    Chart(Rc<Chart>),
    /// The event is `What::Point`.
    Plot(Rc<Plot>),
    /// A coloured disc with a few letters. Without a colour it has that of
    /// the person whose number they are.
    Disc { color: Option<Color>, text: Rc<str> },
    Switch(bool),
    Slider { v: f32, from: f32, to: f32, step: f32, unit: Rc<str> },
    /// One of several. `open`: all lie side by side if there is room. `tabs`:
    /// "next tab" works from everywhere on the page.
    Choice { names: Vec<Rc<str>>, at: usize, open: bool, tabs: bool },
    Field { text: Rc<str>, hint: Rc<str>, most: usize, secret: bool },
    Rows(Rows),
    Carousel { stops: Vec<Stop>, at: usize },
    /// The first child is the row of titles, the others are rows.
    Table(Vec<Column>),
    Places(Places),
    /// Places and boxes of a picture that lies behind the page (`scene`).
    Scene(Set),
    /// The help of what the last person is at.
    Explain { lines: u16 },
    /// Pictures of keys or buttons that are bound to something. `waiting`:
    /// the next key is the answer.
    Keys { chords: Vec<Vec<Icon>>, pad: PadKind, waiting: Option<Rc<str>> },
    /// A button picture with a word, while such pictures are shown.
    Hint { action: Action, text: Text },
    /// How to hear more about what the last person is at, if there is more: by a controller or keys, a
    /// mouse, a finger (`Page::told`).
    More { word: Rc<str>, mouse: Rc<str>, touch: Rc<str> },
}

impl std::fmt::Debug for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let s = match self {
            Kind::Row { .. } => "Row",
            Kind::Column => "Column",
            Kind::Stack => "Stack",
            Kind::Grid { .. } => "Grid",
            Kind::Flow { .. } => "Flow",
            Kind::Scroll { .. } => "Scroll",
            Kind::Text(t) => return write!(f, "Text({:?})", t.text),
            Kind::Picture { .. } => "Picture",
            Kind::Sign(s, _) => return write!(f, "Sign({s:?})"),
            Kind::Space => "Space",
            Kind::Progress(_) => "Progress",
            Kind::Steps { .. } => "Steps",
            Kind::Chart(_) => "Chart",
            Kind::Plot(_) => "Plot",
            Kind::Disc { .. } => "Disc",
            Kind::Switch(_) => "Switch",
            Kind::Slider { .. } => "Slider",
            Kind::Choice { .. } => "Choice",
            Kind::Field { .. } => "Field",
            Kind::Rows(_) => "Rows",
            Kind::Carousel { .. } => "Carousel",
            Kind::Table(_) => "Table",
            Kind::Places(_) => "Places",
            Kind::Scene(_) => "Scene",
            Kind::Explain { .. } => "Explain",
            Kind::Keys { .. } => "Keys",
            Kind::Hint { .. } => "Hint",
            Kind::More { .. } => "More",
        };
        f.write_str(s)
    }
}

/// See `Node::picks`: the event is that of a choice with this id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picks {
    pub id: Id,
    pub n: usize,
    /// "Next tab" goes to the next one.
    pub tabs: bool,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: Id,
    pub kind: Kind,
    pub w: Len,
    pub h: Len,
    /// In units; 0 for `most`: no limit.
    pub least_w: f32,
    pub least_h: f32,
    pub most_w: f32,
    pub most_h: f32,
    /// Added to the padding of the plate.
    pub pad: Sides,
    /// Between children; `None`: the theme's.
    pub gap: Option<f32>,
    /// Of the children across the direction …
    pub align: Align,
    /// … and along it.
    pub justify: Align,
    /// Of this one, instead of the container's `align`.
    pub own: Option<Align>,
    /// In a `Stack`: 0 left or top to 1 right or bottom.
    pub anchor: (f32, f32),
    pub plate: Option<Plate>,
    /// A box of the skin's own instead (`look.<name>` in its theme); the plate
    /// if there is none of that name.
    pub look: Option<Rc<str>>,
    /// Its own colour, for the layers of a box that want one.
    pub paint: Option<Color>,
    /// Can be focused and pressed. Controls are by themselves.
    pub press: bool,
    /// The control inside is focused, clicked and marked as a whole.
    pub holds: bool,
    /// Seconds "confirm" must be held on a controller. A click, a tap and a key act at once; a press that
    /// was too short is a [`What::Short`](crate::ui::What::Short).
    pub hold: f32,
    /// This action presses it from everywhere on the page.
    pub key: Option<Action>,
    /// Pressing it chooses an option of a choice that is not here as such.
    pub picks: Option<Picks>,
    /// Of a choice: its name is a button of its own, see `Page::opens`. There is a blank behind it for a sign.
    pub opens: bool,
    /// Of a choice: a bit for each of its names that cannot be had now. They are pale, and who presses one is told why.
    pub shut: u16,
    pub chosen: bool,
    /// Visible, but nobody can use it.
    pub off: bool,
    /// Only this person can focus what is inside.
    pub owner: Option<usize>,
    /// Where the focus begins.
    pub first: bool,
    /// Where this person begins.
    pub seat: Option<usize>,
    /// In a row that has not enough room this is left out.
    pub spare: bool,
    /// Of a row that turns: it does only where the least of what is inside has no room beside each
    /// other. Long texts have several lines before.
    pub late: bool,
    /// A text that is left out, and its place left empty, unless all of it can
    /// be read.
    pub whole: bool,
    /// Of a slider: how finely its number can be typed, where that is finer than its steps (else 0).
    pub fine: f32,
    /// A text of which only the beginning is told if not all of it fits: whole sentences, where
    /// there is room for one. All of it can be read elsewhere.
    pub begun: bool,
    /// Of a [`scroll`]: it begins at its lower end and stays there while something comes, unless somebody
    /// moves away from it.
    pub ends: bool,
    /// As wide and high as a finger at least, where there are fingers: also the place of a button that
    /// is not there now, so that nothing moves when it comes. A control in a row with it is as wide as
    /// both.
    pub thumb: bool,
    /// May be narrower than a finger: where a whole row of them has to fit, as the keys of a keyboard on
    /// a phone held upright.
    pub slim: bool,
    /// A line that may be too long: it moves past when somebody is at it, and
    /// all of it can be read elsewhere.
    pub brief: bool,
    /// `pad` is all the room around what is inside, whatever the plate says.
    pub tight: bool,
    /// Of a row or a grid: a dotted way leads from the disc (`Kind::Disc`) in each child to that in
    /// the next one beside it.
    pub trail: bool,
    /// Moving stays inside while there is something in that direction, and
    /// who comes back finds what they left.
    pub group: bool,
    /// At the end of a group: go on at its other end.
    pub wraps: bool,
    /// Where a push in each direction leads from here, in the order of `DIRS`;
    /// `NONE`: to what is nearest there.
    pub ways: [Id; 4],
    /// Whoever points at this or touches it means the one with this name: the
    /// picture above a button, for example.
    pub means: Id,
    pub help: Rc<str>,
    /// Its box or picture reaches the edge of the screen, over the safe area.
    pub bleed: bool,
    /// The picture of its button lies on its lower right corner and takes no room, as on signs.
    pub hint_over: bool,
    /// Of a text with a number of lines: never narrower than these lines need.
    pub roomy: bool,
    /// Of a text with a number of lines: always as high as all of them.
    pub steady: bool,
    /// Of something with an id: it is seen or it is not, and goes softly from one to the other.
    pub fades: Option<bool>,
    /// The names over the columns of the list below: as far in as the rows of that list, beside whose bar
    /// (and first letters, if this is true) nothing stands.
    pub heads: Option<bool>,
    /// Of a picture: only this rectangle, 0 to 1.
    pub part: Option<Rect>,
    /// Of a picture: others of the same size for the states of the button it
    /// stands in: with the focus, chosen, and when it cannot be used.
    pub stages: [Pic; 3],
    /// Of a slider: places on it worth a look, in its own numbers.
    pub marks: Rc<[(f32, Color)]>,
    /// It hangs on what contains it and needs no room there.
    pub float: Option<Float>,
    pub kids: Vec<Node>,
}

/// An ornament: a chain, a rope, a beam. It has a size of its own (`Part`: of
/// what contains it), may stick out, and lies under or over its neighbours.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Float {
    /// This point of what contains it, 0 to 1 …
    pub at: (f32, f32),
    /// … is this point of the ornament …
    pub pin: (f32, f32),
    /// … after it was moved by so many units.
    pub by: (f32, f32),
    pub over: bool,
}

thread_local! {
    /// The help of all that have none: there are hundreds of them on a page.
    static NOTHING: Rc<str> = "".into();
    static MARKS: Rc<[(f32, Color)]> = Rc::from([]);
}

// (`inline`: skins and pages make hundreds of nodes in small steps, and a call would copy all of
// it every time)
impl Node {
    /// The choices with these names open something: they show one name between two arrows, however
    /// much room there is.
    pub(crate) fn open_with(&mut self, names: &[Id]) {
        if let Kind::Choice { open, tabs, .. } = &mut self.kind
            && names.contains(&self.id)
        {
            // (tabs lie side by side where there is room, and open a list where there is none)
            (*open, self.opens) = (*open && *tabs, true);
        }
        self.kids.iter_mut().for_each(|k| k.open_with(names));
    }

    /// What can be pressed with one of these names has this sign: a line at its end, half as high as it is, where its
    /// other sign is or before that one (so those stay below each other); anything else in the middle of its upper edge,
    /// for signs of many kinds stand in the corners.
    /// Where a look has put it somewhere itself ([`besides`]) it stays.
    pub(crate) fn mark(&mut self, all: &Rc<[(Id, Sign)]>) {
        if let Kind::Rows(r) = &mut self.kind {
            // (they are made when they are seen)
            let (row, all) = (r.row.clone(), all.clone());
            r.row = Rc::new(move |n| {
                let mut row = row(n);
                row.mark(&all);
                row
            });
        }
        match all.iter().find(|(id, _)| self.press && *id == self.id) {
            Some((id, s)) if !self.has_mark(*id) => {
                // (as large as the signs of a line)
                if matches!(self.kind, Kind::Row { .. }) {
                    let signs = self.kids.iter().rev().take_while(|k| matches!(k.kind, Kind::Sign(..))).count();
                    self.kids.insert(self.kids.len() - signs, besides(*id, *s).width(Len::Units(32.0)).height(Len::Units(32.0)).own(Align::Center));
                } else {
                    self.kids.push(besides(*id, *s).lies((0.5, 0.0), (0.5, 0.0), (0.0, 4.0)));
                }
            }
            Some(_) => {}
            None => self.kids.iter_mut().for_each(|k| k.mark(all)),
        }
    }

    fn has_mark(&self, of: Id) -> bool {
        self.kids.iter().any(|k| k.means == of || k.has_mark(of))
    }

    pub fn new(kind: Kind) -> Node {
        Node {
            id: Id::NONE,
            kind,
            w: Len::Fit,
            h: Len::Fit,
            least_w: 0.0,
            least_h: 0.0,
            most_w: 0.0,
            most_h: 0.0,
            pad: Sides::default(),
            gap: None,
            align: Align::Stretch,
            justify: Align::Start,
            own: None,
            anchor: (0.0, 0.0),
            plate: None,
            look: None,
            paint: None,
            press: false,
            holds: false,
            hold: 0.0,
            key: None,
            picks: None,
            opens: false,
            shut: 0,
            chosen: false,
            off: false,
            owner: None,
            first: false,
            seat: None,
            spare: false,
            late: false,
            whole: false,
            fine: 0.0,
            begun: false,
            ends: false,
            thumb: false,
            slim: false,
            brief: false,
            tight: false,
            trail: false,
            group: false,
            wraps: false,
            ways: [Id::NONE; 4],
            means: Id::NONE,
            help: NOTHING.with(Rc::clone),
            bleed: false,
            hint_over: false,
            roomy: false,
            steady: false,
            fades: None,
            heads: None,
            part: None,
            stages: [Id::NONE; 3],
            marks: MARKS.with(Rc::clone),
            float: None,
            kids: Vec::new(),
        }
    }

    #[inline]
    pub fn id(mut self, id: impl Into<Id>) -> Node {
        self.id = id.into();
        self
    }

    #[inline]
    pub fn width(mut self, w: Len) -> Node {
        self.w = w;
        self
    }

    #[inline]
    pub fn height(mut self, h: Len) -> Node {
        self.h = h;
        self
    }

    /// Take all the room in both directions.
    #[inline]
    pub fn fill(self) -> Node {
        self.width(Len::Fill(1.0)).height(Len::Fill(1.0))
    }

    /// Take the rest of the row.
    #[inline]
    pub fn wide(self) -> Node {
        self.width(Len::Fill(1.0))
    }

    #[inline]
    pub fn tall(self) -> Node {
        self.height(Len::Fill(1.0))
    }

    /// Smallest size in units.
    #[inline]
    pub fn least(mut self, w: f32, h: f32) -> Node {
        (self.least_w, self.least_h) = (w, h);
        self
    }

    /// A table of which somebody says how high it may get: it is as high as all of its rows, and where that is too much
    /// they move.
    pub(crate) fn shows_all(&self) -> bool {
        matches!(self.kind, Kind::Table(_)) && matches!(self.h, Len::Fit) && self.most_h > 0.0
    }

    /// Largest size in units, 0: any.
    #[inline]
    pub fn most(mut self, w: f32, h: f32) -> Node {
        (self.most_w, self.most_h) = (w, h);
        self
    }

    /// All the room there is around what is inside, whatever the plate says.
    #[inline]
    pub fn rim(mut self, r: Sides) -> Node {
        (self.pad, self.tight) = (r, true);
        self
    }

    #[inline]
    pub fn pad(mut self, x: f32, y: f32) -> Node {
        self.pad = Sides::of(x, y);
        self
    }

    #[inline]
    pub fn gap(mut self, g: f32) -> Node {
        self.gap = Some(g);
        self
    }

    #[inline]
    pub fn align(mut self, across: Align, along: Align) -> Node {
        (self.align, self.justify) = (across, along);
        self
    }

    #[inline]
    pub fn own(mut self, a: Align) -> Node {
        self.own = Some(a);
        self
    }

    #[inline]
    pub fn anchor(mut self, x: f32, y: f32) -> Node {
        self.anchor = (x, y);
        self
    }

    #[inline]
    pub fn plate(mut self, p: Plate) -> Node {
        self.plate = Some(p);
        self
    }

    /// A box of the skin's own: `look.<name>` in its theme.
    #[inline]
    pub fn look(mut self, name: &str) -> Node {
        self.look = Some(name.into());
        self.plate = self.plate.or(Some(Plate::Quiet));
        self
    }

    #[inline]
    pub fn paint(mut self, c: Color) -> Node {
        self.paint = Some(c);
        self
    }

    /// Of a picture: only this part, 0 to 1.
    #[inline]
    pub fn part(mut self, x: f32, y: f32, w: f32, h: f32) -> Node {
        self.part = Some(Rect::new(x, y, w, h));
        self
    }

    /// Of a picture: those with the focus, chosen, and when it cannot be used,
    /// by their names; empty: the same.
    #[inline]
    pub fn stages(mut self, focus: &str, chosen: &str, off: &str) -> Node {
        self.stages = [focus, chosen, off].map(|n| if n.is_empty() { Id::NONE } else { id(n) });
        self
    }

    /// An ornament: `pin` of it hangs at `at` of what contains it, moved by so
    /// many units, under its plate: a chain begins behind a board. Whatever
    /// comes later on the page lies over it.
    #[inline]
    pub fn hangs(mut self, at: (f32, f32), pin: (f32, f32), by: (f32, f32)) -> Node {
        self.float = Some(Float { at, pin, by, over: false });
        self
    }

    /// The same over everything else there.
    #[inline]
    pub fn lies(mut self, at: (f32, f32), pin: (f32, f32), by: (f32, f32)) -> Node {
        self.float = Some(Float { at, pin, by, over: true });
        self
    }

    #[inline]
    pub fn help(mut self, s: &str) -> Node {
        self.help = s.into();
        self
    }

    #[inline]
    pub fn hold(mut self, seconds: f32) -> Node {
        self.hold = seconds;
        self
    }

    #[inline]
    pub fn key(mut self, a: Action) -> Node {
        self.key = Some(a);
        self
    }

    /// Pressing it chooses option `n` of the choice `id`.
    #[inline]
    pub fn picks(mut self, id: Id, n: usize, tabs: bool) -> Node {
        self.picks = Some(Picks { id, n, tabs });
        self
    }

    #[inline]
    pub fn chosen(mut self, on: bool) -> Node {
        self.chosen = on;
        self
    }

    #[inline]
    pub fn off(mut self, off: bool) -> Node {
        self.off = off;
        self
    }

    #[inline]
    pub fn owner(mut self, seat: usize) -> Node {
        self.owner = Some(seat);
        self
    }

    #[inline]
    pub fn begins(mut self, seat: Option<usize>) -> Node {
        self.seat = seat;
        self
    }

    #[inline]
    pub fn spare(mut self) -> Node {
        self.spare = true;
        self
    }

    #[inline]
    pub fn late(mut self) -> Node {
        self.late = true;
        self
    }

    /// One line that may be too long: it moves past when somebody is at it. Only
    /// for what can be read elsewhere as a whole.
    #[inline]
    pub fn brief(mut self) -> Node {
        self.brief = true;
        self
    }

    /// A text that is left out unless all of it can be read.
    #[inline]
    pub fn whole(mut self) -> Node {
        self.whole = true;
        self
    }

    /// A text of which only the beginning is told if not all of it fits. Only for what can be read
    /// elsewhere as a whole.
    #[inline]
    pub fn begun(mut self) -> Node {
        self.begun = true;
        self
    }

    /// A window that begins at its lower end, such as one on a chat, see [`Node::ends`].
    #[inline]
    pub fn at_end(mut self) -> Node {
        self.ends = true;
        self
    }

    /// As large as a finger at least, whatever its width says, see [`Node::thumb`].
    #[inline]
    pub fn thumb(mut self) -> Node {
        self.thumb = true;
        self
    }

    /// See [`Node::slim`].
    #[inline]
    pub fn slim(mut self, on: bool) -> Node {
        self.slim = on;
        self
    }

    #[inline]
    pub fn first(mut self) -> Node {
        self.first = true;
        self
    }

    #[inline]
    pub fn group(mut self) -> Node {
        self.group = true;
        self
    }

    #[inline]
    pub fn wraps(mut self) -> Node {
        (self.group, self.wraps) = (true, true);
        self
    }

    /// A push in this direction leads to `to`. The other way has to be said
    /// there; `Scene::check` finds what is missing.
    #[inline]
    pub fn way(mut self, dir: Dir, to: impl Into<Id>) -> Node {
        self.ways[DIRS.iter().position(|d| *d == dir).unwrap_or(0)] = to.into();
        self
    }

    #[inline]
    pub fn means(mut self, id: impl Into<Id>) -> Node {
        self.means = id.into();
        self
    }

    pub fn roomy(mut self) -> Node {
        self.roomy = true;
        self
    }

    /// Seen or not, under an id of its own: whenever that changes it fades. Two of them on top of each other make one
    /// thing out of another.
    pub fn fades(mut self, id: impl Into<Id>, seen: bool) -> Node {
        (self.id, self.fades) = (id.into(), Some(seen));
        self
    }

    pub fn steady(mut self) -> Node {
        self.steady = true;
        self
    }

    /// Of a picture.
    pub fn fitted(mut self, how: Fit) -> Node {
        if let Kind::Picture { fit, .. } = &mut self.kind {
            *fit = how;
        }
        self
    }

    pub fn trail(mut self) -> Node {
        self.trail = true;
        self
    }

    pub fn hint_over(mut self) -> Node {
        self.hint_over = true;
        self
    }

    #[inline]
    pub fn bleed(mut self) -> Node {
        self.bleed = true;
        self
    }

    // of texts; anything else is left alone

    #[inline]
    pub fn role(mut self, r: Role) -> Node {
        if let Kind::Text(t) | Kind::Hint { text: t, .. } = &mut self.kind {
            t.role = r;
        }
        self
    }

    #[inline]
    pub fn times(mut self, n: f32) -> Node {
        if let Kind::Text(t) = &mut self.kind {
            t.times = n;
        }
        self
    }

    #[inline]
    pub fn tone(mut self, t: Tone) -> Node {
        match &mut self.kind {
            Kind::Text(x) => x.tone = t,
            Kind::Sign(_, x) | Kind::Picture { tint: x, .. } => *x = t,
            _ => {}
        }
        self
    }

    #[inline]
    pub fn centered(mut self) -> Node {
        match &mut self.kind {
            Kind::Text(t) => t.align = 0.5,
            // (as a choice has its value)
            Kind::Field { .. } => self.justify = Align::Center,
            _ => {}
        }
        self
    }

    #[inline]
    pub fn right(mut self) -> Node {
        if let Kind::Text(t) = &mut self.kind {
            t.align = 1.0;
        }
        self
    }

    #[inline]
    pub fn lines(mut self, n: u16) -> Node {
        if let Kind::Text(t) = &mut self.kind {
            t.lines = n;
        }
        self
    }
}

pub fn row(kids: Vec<Node>) -> Node {
    Node { kids, align: Align::Center, ..Node::new(Kind::Row { turns: false }) }
}

/// A row that becomes a column where it is too narrow.
pub fn turning(kids: Vec<Node>) -> Node {
    Node { kids, align: Align::Center, ..Node::new(Kind::Row { turns: true }) }
}

pub fn column(kids: Vec<Node>) -> Node {
    Node { kids, ..Node::new(Kind::Column) }
}

/// All in the same place, by their `anchor`. A `Plate::Bubble` over a chart stands beside the moment
/// somebody looks at, on the side with more room, and takes none of its own.
pub fn stack(kids: Vec<Node>) -> Node {
    Node { kids, ..Node::new(Kind::Stack) }
}

pub fn grid(least: f32, most: usize, kids: Vec<Node>) -> Node {
    Node { kids, ..Node::new(Kind::Grid { least, most, even: false }) }
}

/// A grid whose columns do not become wider where it has only a few children.
pub fn even_grid(least: f32, most: usize, kids: Vec<Node>) -> Node {
    Node { kids, ..Node::new(Kind::Grid { least, most, even: true }) }
}

/// Things of different heights in columns that end at about the same height, read from top to
/// bottom.
pub fn flow(least: f32, most: usize, kids: Vec<Node>) -> Node {
    Node { kids, ..Node::new(Kind::Flow { least, most }) }
}

pub fn scroll(id: impl Into<Id>, kid: Node) -> Node {
    Node { kids: vec![kid], ..Node::new(Kind::Scroll { across: false }).id(id).fill() }
}

pub fn space() -> Node {
    Node::new(Kind::Space).fill()
}

fn words(s: &str, role: Role) -> Text {
    Text { text: s.into(), rich: false, role, tone: Tone::Ink, align: 0.0, lines: 1, times: 1.0 }
}

/// Text of any length.
pub fn text(s: &str) -> Node {
    Node::new(Kind::Text(Text { lines: 0, ..words(s, Role::Body) }))
}

/// Text of any length with `*emphasis*`. Never with what somebody typed. A line of nothing but
/// emphasis right above a list ("• …") is the heading of that list.
pub fn rich(s: &str) -> Node {
    let all = |s: &str| Node::new(Kind::Text(Text { lines: 0, rich: true, ..words(s, Role::Body) }));
    let lines: Vec<&str> = s.lines().collect();
    let heads: Vec<(usize, &str)> = lines.windows(2).enumerate().filter_map(|(n, l)| Some((n, heading(l[0])?)).filter(|_| l[1].starts_with("• "))).collect();
    if heads.is_empty() {
        return all(s);
    }
    let mut kids = Vec::new();
    let mut from = 0;
    let ends = heads.iter().map(|h| Some(*h)).chain([None]);
    for head in ends {
        let part = lines[from..head.map_or(lines.len(), |h| h.0)].join("\n");
        if !part.trim().is_empty() {
            kids.push(all(part.trim_matches('\n')));
        }
        if let Some((n, name)) = head {
            kids.push(Node::new(Kind::Text(Text { lines: 2, rich: true, times: 0.8, ..words(name, Role::Head) })).pad(0.0, 4.0));
            from = n + 1;
        }
    }
    column(kids).gap(4.0)
}

/// What stands between the stars of a line that has nothing else.
fn heading(line: &str) -> Option<&str> {
    let name = line.strip_prefix('*')?.strip_suffix('*').filter(|n| !n.is_empty() && !n.ends_with('\\'))?;
    // (a star that is meant as one has a backslash before it)
    (!name.replace("\\*", "").contains('*')).then_some(name)
}

pub fn note(s: &str) -> Node {
    Node::new(Kind::Text(Text { tone: Tone::Note, ..words(s, Role::Note) }))
}

/// One line that is a name.
pub fn label(s: &str) -> Node {
    Node::new(Kind::Text(words(s, Role::Label)))
}

pub fn head(s: &str) -> Node {
    Node::new(Kind::Text(words(s, Role::Head)))
}

pub fn title(s: &str) -> Node {
    Node::new(Kind::Text(words(s, Role::Title)))
}

pub fn number(s: &str) -> Node {
    Node::new(Kind::Text(Text { align: 1.0, ..words(s, Role::Table) }))
}

pub fn picture(pic: impl Into<Pic>, w: f32, h: f32) -> Node {
    let kind = Kind::Picture { pic: pic.into(), fit: Fit::Cover, tint: Tone::Is([255; 4]), radius: 0.0 };
    Node::new(kind).width(Len::Units(w)).height(Len::Units(h))
}

/// What the application draws in [`live`]. Nobody is asked for it.
pub const LIVE: Pic = id("the match in a frame");

/// The match that runs behind the pages of other looks, in a place of its own on this page: as
/// much of it as there is room for. `instead` is seen until it has begun, between two of them,
/// and where there is none (`Ui::live_at`, `Ui::set_live`).
pub fn live(instead: Node) -> Node {
    stack(vec![instead, picture(LIVE, 1.0, 1.0).fill()])
}

/// A person's number on their colour, `node::disc(color, number)`.
pub fn disc(color: Color, number: usize) -> Node {
    let n = Node::new(Kind::Disc { color: Some(color), text: number.to_string().into() });
    n.width(Len::Units(44.0)).height(Len::Units(44.0))
}

/// A place nobody has: its number in a ring, without a colour.
pub fn hollow(number: usize) -> Node {
    disc([0; 4], number)
}

/// The number of somebody at this screen, from 0, in their colour.
pub fn seat(n: usize) -> Node {
    let mut d = disc([0; 4], n + 1);
    if let Kind::Disc { color, .. } = &mut d.kind {
        *color = None;
    }
    d
}

/// The small sign for what an item has besides ([`Item::mark`](crate::page::Item::mark)): it can be
/// told from what is below it whatever that is.
pub fn besides(of: Id, s: Sign) -> Node {
    let dot = Node::new(Kind::Disc { color: Some([24, 22, 26, 235]), text: "".into() }).fill();
    let sign = sign(s, 16.0).tone(Tone::Is([255, 250, 238, 255])).anchor(0.5, 0.5);
    stack(vec![dot, sign]).width(Len::Units(28.0)).height(Len::Units(28.0)).means(of)
}

pub fn sign(s: Sign, size: f32) -> Node {
    Node::new(Kind::Sign(s, Tone::Ink)).width(Len::Units(size)).height(Len::Units(size))
}

pub fn progress(part: f32) -> Node {
    Node::new(Kind::Progress(part))
}

/// How many of them are done, each as a mark.
pub fn steps(done: usize, of: usize) -> Node {
    let n = |v: usize| v.min(999) as u16;
    Node::new(Kind::Steps { done: n(done.min(of)), of: n(of) })
}

pub fn chart(c: Chart) -> Node {
    Node::new(Kind::Chart(Rc::new(c)))
}

pub fn plot(id: impl Into<Id>, p: Plot) -> Node {
    Node::new(Kind::Plot(Rc::new(p))).id(id)
}

/// Anything as a button.
pub fn press(id: impl Into<Id>, n: Node) -> Node {
    Node { press: true, ..n }.id(id)
}

pub fn button(id: impl Into<Id>, name: &str) -> Node {
    let n = row(vec![label(name).centered().wide()]);
    press(id, n).plate(Plate::Button)
}

/// `help` says what it does: it is its only name.
pub fn icon_button(id: impl Into<Id>, s: Sign, help: &str) -> Node {
    let n = row(vec![sign(s, 36.0)]).align(Align::Center, Align::Center).least(64.0, 0.0);
    press(id, n).plate(Plate::Button).help(help)
}

pub fn switch(on: bool) -> Node {
    Node::new(Kind::Switch(on))
}

pub fn slider(v: f32, from: f32, to: f32, step: f32) -> Node {
    Node::new(Kind::Slider { v, from, to, step, unit: "".into() })
}

/// A slider that also writes its value, as in "80 %".
pub fn slider_in(unit: &str, v: f32, from: f32, to: f32, step: f32) -> Node {
    Node::new(Kind::Slider { v, from, to, step, unit: unit.into() })
}

fn choose(names: &[&str], at: usize, open: bool, tabs: bool) -> Node {
    let names: Vec<Rc<str>> = names.iter().map(|n| Rc::from(*n)).collect();
    let at = at.min(names.len().saturating_sub(1));
    Node::new(Kind::Choice { names, at, open, tabs })
}

/// One of several with an arrow on both sides.
pub fn choice(names: &[&str], at: usize) -> Node {
    choose(names, at, false, false)
}

/// The same with all options side by side where there is room.
pub fn options(names: &[&str], at: usize) -> Node {
    choose(names, at, true, false)
}

/// The parts of a page.
pub fn tabs(id: impl Into<Id>, names: &[&str], at: usize) -> Node {
    choose(names, at, true, true).id(id)
}

/// A field that is at least so high (`Node::least`) is written in over several lines.
pub const MANY_LINES: f32 = 100.0;

pub fn field(text: &str, hint: &str, most: usize) -> Node {
    Node::new(Kind::Field { text: text.into(), hint: hint.into(), most, secret: false })
}

/// A line with a name on the left and a control on the right.
pub fn setting(id: impl Into<Id>, name: &str, control: Node) -> Node {
    let id = id.into();
    let n = row(vec![label(name).lines(2).wide(), control.id(id)]);
    Node { holds: true, ..n }.plate(Plate::Row).gap(24.0)
}

pub fn rows(id: impl Into<Id>, count: usize, row_h: f32, row: impl Fn(usize) -> Node + 'static) -> Node {
    let rows = Rows { count, row: Rc::new(row), row_h, card_w: 0.0, letters: Rc::from([]), chosen: None, ids: Rc::from([]), steady: false, dense: false };
    Node::new(Kind::Rows(rows)).id(id).fill()
}

/// A grid of cards in a window.
pub fn cards(id: impl Into<Id>, count: usize, card_w: f32, card_h: f32, card: impl Fn(usize) -> Node + 'static) -> Node {
    let mut n = rows(id, count, card_h, card);
    if let Kind::Rows(r) = &mut n.kind {
        r.card_w = card_w;
    }
    n
}

/// The first letters of sorted names, for `Rows::letters`.
pub fn letters<'a>(names: impl Iterator<Item = &'a str>) -> Rc<[(char, usize)]> {
    let mut out: Vec<(char, usize)> = Vec::new();
    for (i, n) in names.enumerate() {
        let c = n.chars().next().and_then(|c| c.to_uppercase().next()).unwrap_or('#');
        let c = if c.is_alphabetic() { c } else { '#' };
        if out.last().is_none_or(|l| l.0 != c) {
            out.push((c, i));
        }
    }
    out.into()
}

pub fn carousel(id: impl Into<Id>, stops: Vec<Stop>, at: usize) -> Node {
    let at = at.min(stops.len().saturating_sub(1));
    Node::new(Kind::Carousel { stops, at }).id(id)
}

pub fn table(id: impl Into<Id>, columns: Vec<Column>, body: Vec<Node>) -> Node {
    // (where the first column stands above the others, their titles may take two lines)
    let above = columns.first().is_some_and(|c| c.above);
    let titles = columns.iter().map(|c| {
        let mut n = if above { note(&c.title).lines(2).roomy() } else { note(&c.title) };
        if let Kind::Text(t) = &mut n.kind {
            t.align = c.align;
        }
        n
    });
    let mut kids = vec![row(titles.collect())];
    kids.extend(body);
    Node { kids, ..Node::new(Kind::Table(columns)).id(id).fill() }
}

/// Free places without a picture of their own.
pub fn places(id: impl Into<Id>, kids: Vec<((f32, f32), Node)>) -> Node {
    let (at, kids) = kids.into_iter().unzip();
    let p = Places { pic: None, size: None, at, pin: (0.5, 0.5), spread: true, areas: Vec::new() };
    Node { kids, ..Node::new(Kind::Places(p)).id(id).fill() }
}

/// Things at the places and in the boxes of a scene, by their names.
pub fn on_scene(scene: &Rc<Scene>, layout: usize, kids: Vec<(Id, Node)>) -> Node {
    let (at, kids) = kids.into_iter().unzip();
    Node { kids, ..Node::new(Kind::Scene(Set { scene: scene.clone(), layout, at })).fill().bleed() }
}

pub fn explain(lines: u16) -> Node {
    Node::new(Kind::Explain { lines })
}

pub fn hint(action: Action, name: &str) -> Node {
    Node::new(Kind::Hint { action, text: words(name, Role::Body) })
}
