//! Everything together: pages on top of each other, who is where, and what
//! they do. The application gives pages and gets events.

use crate::{
    art::{self, Art, HintSet, Slant},
    board::{self, Do},
    draw::{Behind, Cmd, Color, List, Pic, State, WHITE, faded, mixed},
    files::{self, Large},
    focus,
    geom::{DIRS, Dir, Rect},
    node::*,
    packed::{self, Picture},
    page::{BACK, Body, EMPTY, Page, Rank, Told},
    scene::{self, Cover, Drawn, Point, Scene},
    paint::{Asks, Held, Here, Painted, Painter, Typed, token_reach},
    parts::{self, Part},
    screen::{Measures, Room, Screen},
    scroll::Scroll,
    skin::{Backdrop, Go, Skin, standard},
    text::Fonts,
    theme::{Marker, Plate, Role, Theme, ink_on},
    tree::{Item, Lay, NONE, Tree},
};
use std::{collections::HashMap, rc::Rc};
use wusel_input::{
    action::{Action, Context},
    bindings::Heard,
    draw::Image,
    entry::{self, Entry, Field},
    hints::Hints,
    input::{Input, Out, View},
    mapper::{Act, Phase},
    seat::{MAX_SEATS, SeatEvent},
};

/// What a page is made from. It is kept: another skin or screen arranges it
/// anew without the application.
#[derive(Clone)]
pub enum Source {
    Page(Page),
    Made(Rc<dyn Fn(&Room, &Theme) -> Node>),
}

impl From<Page> for Source {
    fn from(p: Page) -> Source {
        Source::Page(p)
    }
}

impl From<Node> for Source {
    fn from(n: Node) -> Source {
        Source::Made(Rc::new(move |_, _| n.clone()))
    }
}

/// Where a sheet lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Center,
    Bottom,
    /// Next to this, like an open list.
    At(Id),
    /// Next to something the application draws there (`Backdrop::Clear`), in pixels of the window.
    Beside(Rect),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub id: Id,
    /// Of a row or card in a list.
    pub index: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// They went there: show what it is about.
    Focus,
    Press,
    /// A button that has to be held was let go too early: say so, or nobody knows.
    Short,
    /// "Details", the right mouse button, a long touch.
    More,
    Choose(usize),
    Switch(bool),
    Slide(f32),
    /// Somebody points at the picture of a `Plot` or the field of a `Chart`, 0 to 1 to the right
    /// and down.
    Point { at: (f32, f32), grip: Grip },
    /// The wheel over a page of lines (`Plot::lines`), in steps down.
    Roll(f32),
    /// The text while it is typed …
    Text(String),
    /// … and that it is finished. After `Undone` it is as before.
    Done,
    Undone,
    /// Nobody types any more, but nothing is finished: they put the phone's keyboard away.
    Left,
    /// "Back", and nothing on the page takes it.
    Back,
    /// Any other action.
    Act(Action),
    Seat(SeatEvent),
}

/// What a pointer does on a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    /// It is there, nothing is held.
    Over,
    Down,
    Move,
    Up,
    /// Not after all: as before `Down`.
    Cancel,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub seat: usize,
    /// The page or sheet it happened on.
    pub page: Id,
    pub id: Id,
    pub index: usize,
    pub what: What,
}

/// One page follows another.
#[derive(Clone, Debug, PartialEq)]
pub struct Flight {
    pub from: Rc<str>,
    pub to: Rc<str>,
    pub back: bool,
    /// 0 to 1, as time passes, and the same with a soft begin and end.
    pub t: f32,
    pub eased: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub arranged: u32,
    pub laid: u32,
    pub painted: u32,
}

/// Bytes on the card and waiting for it, without the pages with letters.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OnCard {
    /// Pictures the skin draws itself: small ones, and others that were seen lately.
    pub drawn: usize,
    /// All of the others, in the usual memory.
    pub packed: usize,
    /// Its large ones from files.
    pub large: usize,
    /// What the application lent: small versions of maps, for example.
    pub lent: usize,
    /// How many letters have been read from the fonts (in the usual memory, a
    /// few hundred bytes to some thousand each).
    pub letters: usize,
}

impl OnCard {
    pub fn all(&self) -> usize {
        self.drawn + self.packed + self.large + self.lent
    }
}

/// A picture of the interface.
pub struct Frame<'a> {
    pub list: &'a List,
    /// Not the same as last time.
    pub changed: bool,
    /// Something moves: call `paint` again for the next picture. Otherwise
    /// only after an event, or after `next` seconds.
    pub again: bool,
    /// When something moves by itself the next time. `INFINITY`: never.
    pub next: f64,
}

/// What stays of a page when it is made anew or left.
#[derive(Clone, Default)]
struct Memory {
    here: [Option<Spot>; MAX_SEATS],
    /// The name of the row they are at, and where it was.
    item: [Id; MAX_SEATS],
    rect: [Rect; MAX_SEATS],
    groups: HashMap<(Id, usize), Spot>,
    rows: HashMap<(Id, usize), usize>,
    scrolls: HashMap<Id, Scroll>,
    /// Of the windows that stay at their end (`Node::ends`): how far down it was.
    ends: HashMap<Id, f32>,
    slides: HashMap<Id, f32>,
}

#[derive(Clone, Copy)]
struct Change {
    go: Go,
    since: f64,
    back: bool,
}

struct Layer {
    id: Id,
    kind: Rc<str>,
    source: Source,
    owner: Option<usize>,
    sheet: Option<Place>,
    tree: Tree,
    at: Rect,
    first: Id,
    arranged: bool,
    laid: bool,
    painted: bool,
    again: bool,
    list: List,
    texts: Vec<Painted>,
    ringed: Vec<Rect>,
    /// Where the letters are that somebody types.
    written: Vec<crate::paint::Written>,
    /// Where it shows the match (`node::live`).
    live: Option<Rect>,
    /// The page shows no help itself, or not this one.
    unexplained: bool,
    /// The strip with the help below it (`Page::told`): its lines, and its height in pixels.
    foot: (u16, f32),
    /// Somebody has touched something here: before that the help is about nothing.
    touched: bool,
    /// What somebody did something to last: it stays where it is on the screen when something appears
    /// or vanishes above it.
    used: Id,
    memory: Memory,
    enter: Option<Change>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Mouse,
    Touch,
    /// A controller, or a keyboard.
    Pad,
    Keys,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    None,
    Slider,
    /// The handle of a scroll bar, held at this distance from its top.
    Bar(usize, f32),
    Pan(usize),
    Letters(usize),
    /// On the picture of a plot.
    Plot,
    /// Along the text somebody types, which is marked.
    Text,
}

/// Somebody without a pointer is on the picture of a plot.
#[derive(Clone, Copy)]
struct Cross {
    page: Id,
    id: Id,
    at: (f32, f32),
    down: bool,
}

#[derive(Clone, Copy)]
struct Press {
    page: Id,
    spot: Spot,
    part: Part,
    since: f64,
    /// By a button or key, not a pointer.
    keys: bool,
    finger: bool,
    /// 0: not to be held. Only buttons of a controller have to be, see [`Node::hold`](crate::node::Node::hold).
    hold: f32,
    done: bool,
    drag: Drag,
}

struct Edit {
    page: Id,
    id: Id,
    text: Vec<char>,
    caret: usize,
    /// The text is marked from here to the caret: the next letter takes its place.
    from: usize,
    /// How far the text was moved when it was painted last (`paint::Written::moved`).
    moved: f32,
    before: String,
    most: usize,
    secret: bool,
    /// Our own letters are there for it …
    board: bool,
    /// … or the system's.
    system: bool,
    shift: bool,
    signs: bool,
    number: Option<Number>,
    /// Which one since the beginning.
    turn: u64,
}

impl Edit {
    /// Nothing is marked any more, and the caret is here.
    fn go(&mut self, to: usize) {
        (self.caret, self.from) = (to, to);
    }

    /// Takes out what is marked; `false`: nothing is.
    fn cut(&mut self) -> bool {
        let (a, b) = (self.from.min(self.caret).min(self.text.len()), self.from.max(self.caret).min(self.text.len()));
        self.text.drain(a..b);
        self.go(a);
        b > a
    }
}

/// The number of a slider while somebody types it. The page hears of it when it is finished.
struct Number {
    from: f32,
    to: f32,
    step: f32,
    fine: f32,
    unit: Rc<str>,
    /// Nothing is typed yet: the first digit takes the place of all.
    marked: bool,
    /// Written as `1,5`.
    comma: bool,
}

impl Number {
    fn least(&self) -> f32 {
        if self.fine > 0.0 { self.fine } else { self.step }
    }

    /// `None`: that is no number, or not one of those that are allowed.
    fn read(&self, text: &str) -> Option<f32> {
        let v = text.trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite())?;
        let near = (self.to - self.from).abs() * 1e-5;
        ((self.from - near)..=(self.to + near)).contains(&v).then(|| slid(v, self.from, self.to, self.least()))
    }

    fn write(&self, v: f32) -> String {
        let text = digits(v, self.step, self.fine);
        if self.comma { text.replace('.', ",") } else { text }
    }

    /// "0 – 20 s".
    fn range(&self) -> Rc<str> {
        format!("{} – {}{}", self.write(self.from), self.write(self.to), self.unit.trim_end()).into()
    }
}

/// A number with as many digits as it needs.
pub(crate) fn digits(v: f32, step: f32, fine: f32) -> String {
    let least = usize::from(step.fract() != 0.0);
    let most = if fine <= 0.0 || fine.fract() == 0.0 { least } else { 3 };
    let near = |n: &usize| (format!("{v:.n$}").parse::<f32>().unwrap_or(v) - v).abs() < 0.0005;
    let n = if fine > 0.0 { (0..=most).find(near).unwrap_or(most) } else { least };
    format!("{v:.n$}")
}

#[derive(Default)]
struct Seat {
    used: bool,
    mode: Mode,
    pointer: (f32, f32),
    /// The mark is visible.
    shown: bool,
    /// Went on by a direction last, not with a pointer.
    steps: bool,
    /// Is where the pointer is, and nobody has used a button or key since.
    points: bool,
    /// The part of a control that is under it.
    over: Option<Part>,
    since: f64,
    press: Option<Press>,
    edit: Option<Edit>,
    finger: bool,
    /// The last thing they did was with a finger, which may be gone again: nothing points at
    /// anything then.
    touches: bool,
    /// A finger rests: its help is shown.
    held: bool,
    /// The stick for lists.
    stick: f32,
    /// So often left or right has come again since it is held.
    held_on: u16,
    /// Moving up and down began at this place across.
    aim: Option<(bool, f32)>,
    cross: Option<Cross>,
    /// Where stick or keys push, and since when.
    push: (f32, f32),
    pushed: f64,
    flick: (f64, f32, usize),
    /// What they pressed with a pointer last, and when.
    pressed: Option<(Id, f64)>,
}

/// A text of so many letters at most is a name, and the first click marks it.
const NAME: usize = 60;
/// Two presses within so many seconds are one double click.
const TWICE: f64 = 0.4;

/// The marker of a person (`theme::Marker`) and where it is.
#[derive(Clone, Default)]
struct Walk {
    /// On which scene and layout its way lies; `None`: on the screen.
    on: Option<(Id, usize)>,
    /// Page and entry it goes to.
    to: (Id, Id),
    way: Vec<Point>,
    since: f64,
    seconds: f32,
    /// Which way it looks.
    heading: (f32, f32),
}

struct Note {
    text: Rc<str>,
    /// What it is about, if its words change ([`Ui::notify_of`]).
    of: &'static str,
    since: f64,
    until: f64,
}

pub struct Ui {
    skin: Rc<dyn Skin>,
    th: Theme,
    /// It is that of this kind of page ([`Skin::theme_of`]).
    special: Option<Rc<str>>,
    fonts: Fonts,
    screen: Screen,
    m: Measures,
    art: Art,
    layers: Vec<Layer>,
    leaving: Option<(Layer, Change)>,
    kept: HashMap<Id, Memory>,
    seats: Vec<Seat>,
    /// Who did something last, and whose buttons are shown.
    last: usize,
    hint_seat: usize,
    /// Keys or a controller are in use here (see `has_buttons`).
    buttons: bool,
    /// The buttons shown are those of a controller.
    pad: bool,
    /// Somebody has a controller here.
    has_pads: bool,
    now: f64,
    painted_at: f64,
    out: List,
    fresh: bool,
    /// What was behind the last page that had everything.
    before: Option<Backdrop>,
    /// Something behind the pages moves.
    moves: bool,
    /// How far the places of a scene are lit and pressed, 0 to 1.
    lights: HashMap<(Id, Id), (f32, f32)>,
    walks: Vec<Walk>,
    /// See [`Ui::set_colors`].
    colors: [Option<Color>; MAX_SEATS],
    /// Something on the scene moves all the time, and which of its pictures
    /// was drawn last.
    lively: bool,
    ticked: i64,
    /// Seconds since the last picture.
    dt: f32,
    /// How much of the evening was shown.
    dimmed: f32,
    /// Help was shown in the last picture.
    tipped: Option<(Rc<str>, Rect)>,
    /// Nothing moved after the last picture: the next movement begins now.
    rested: bool,
    /// The texts of help and messages.
    floating: Vec<Painted>,
    notes: Vec<Note>,
    events: Vec<Event>,
    sounds: Vec<(usize, String)>,
    heard: Vec<(usize, Heard)>,
    pub work: Work,
    /// No movements, only changes.
    pub calm: bool,
    /// The hour of the day on scenes, 0 to 24.
    pub hour: f32,
    /// Draw a pointer for each mouse.
    pub pointers: bool,
    /// Whoever uses a mouse sees what its buttons do, too, where a map is worked on.
    pub mouse_hints: bool,
    /// The same for whoever moves a pointer with a controller or with keys.
    pub pad_pointers: bool,
    /// How large they are, times the usual.
    pub pointer_size: f32,
    /// The system has a keyboard on the screen. Whoever has a controller in the hand still gets
    /// ours, which it can press.
    pub system_keyboard: bool,
    /// So many pixels at the lower edge of the screen are under that keyboard, and how far the pages
    /// have gone up for it.
    covered: f32,
    lift: f32,
    /// How often somebody has begun to type.
    turns: u64,
    /// For the keyboard on the screen, as `de`; and the word on its last key.
    pub language: String,
    pub done_word: String,
}

/// The window that everything of a page is in, if its parts need more room than there is.
const WHOLE: &str = "all of it";
const BOARD: Id = id("keyboard");
/// Seconds until help appears next to what somebody is at.
const HELP: f64 = 0.7;
/// So little height, in units, that every line counts: very large letters.
const LOW: f32 = 640.0;
/// So much higher the help at the lower edge lies in a frame than below one, at most.
const LIFTED: f32 = 20.0;
/// More messages at once hide what they are about.
const NOTES: usize = 4;
/// How far a press moves the cross on a plot, and how far it goes in a second, in heights of the
/// picture.
const CROSS_STEP: f32 = 1.0 / 90.0;
const CROSS_SPEED: f32 = 0.55;

impl Ui {
    pub fn new(skin: Rc<dyn Skin>, fonts: Fonts, screen: Screen) -> Ui {
        let pictures = skin.packed();
        Self::with_pictures(skin, pictures, fonts, screen)
    }

    /// `pictures`: those of the skin, made before, as in another thread. More
    /// can follow (`bring`).
    pub fn with_pictures(skin: Rc<dyn Skin>, pictures: Vec<(Pic, Picture)>, mut fonts: Fonts, screen: Screen) -> Ui {
        let th = skin.theme().clone();
        let m = Measures::new(&screen, &th, &mut fonts);
        let mut ui = Ui {
            skin: skin.clone(),
            th,
            special: None,
            fonts,
            screen,
            m,
            art: Art::default(),
            layers: Vec::new(),
            leaving: None,
            kept: HashMap::new(),
            seats: (0..MAX_SEATS).map(|_| Seat::default()).collect(),
            last: 0,
            hint_seat: 0,
            buttons: false,
            pad: false,
            has_pads: false,
            now: 0.0,
            painted_at: 0.0,
            out: List::default(),
            fresh: true,
            before: None,
            moves: false,
            lights: HashMap::new(),
            walks: vec![Walk::default(); MAX_SEATS],
            colors: [None; MAX_SEATS],
            lively: false,
            ticked: 0,
            dt: 0.0,
            dimmed: 0.0,
            tipped: None,
            rested: true,
            floating: Vec::new(),
            notes: Vec::new(),
            events: Vec::new(),
            sounds: Vec::new(),
            heard: Vec::new(),
            work: Work::default(),
            calm: false,
            hour: 12.0,
            pointers: false,
            mouse_hints: false,
            pad_pointers: false,
            pointer_size: 1.0,
            system_keyboard: entry::SYSTEM,
            covered: 0.0,
            lift: 0.0,
            turns: 0,
            language: "en".into(),
            done_word: "OK".into(),
        };
        ui.seats[0].used = true;
        ui.put_on(skin, pictures);
        ui
    }

    // ---- skin and screen ----

    /// Put on another skin, at any time.
    pub fn wear(&mut self, skin: Rc<dyn Skin>) {
        let pictures = skin.packed();
        self.put_on(skin, pictures);
    }

    /// The same with its pictures, drawn before: that can take seconds. More can
    /// follow (`bring`).
    pub fn put_on(&mut self, skin: Rc<dyn Skin>, pictures: Vec<(Pic, Picture)>) {
        for (name, bytes) in skin.fonts() {
            if !self.fonts.has(&name) {
                self.fonts.add(&name, bytes);
            }
        }
        // those of the skin before
        let small: Vec<_> = self.art.small.drain().map(|s| s.0).collect();
        for pic in small.into_iter().chain(self.art.packed.clear()) {
            self.art.known.remove(&pic);
            self.art.files.change(files::Change::Remove(pic));
        }
        for (pic, i) in self.art.files.put(skin.files()) {
            self.art.known.insert(pic, (i.w as f32, i.h as f32, f64::NEG_INFINITY));
            self.art.fresh.push((pic, i));
        }
        self.bring(pictures, true);
        self.skin = skin;
        self.before = None;
        self.special = self.page_with_a_theme();
        self.take_theme();
        self.renew();
    }

    /// The kind of the open page, if it has a theme of its own.
    fn page_with_a_theme(&self) -> Option<Rc<str>> {
        let page = self.layers.iter().rev().find(|l| l.sheet.is_none())?;
        self.skin.theme_of(&page.kind).map(|_| page.kind.clone())
    }

    fn take_theme(&mut self) {
        let own = self.special.as_ref().and_then(|kind| self.skin.theme_of(kind));
        self.th = own.unwrap_or(self.skin.theme()).clone();
        self.color_seats();
    }

    /// Another page is open: it may have a theme of its own, or the one before had. (What leaves is
    /// painted already.)
    fn dress(&mut self) {
        let special = self.page_with_a_theme();
        if special != self.special {
            self.special = special;
            self.take_theme();
            let leaving = self.leaving.take();
            self.renew();
            self.leaving = leaving;
        }
    }

    /// The colours people have chosen for the match, by seat: their tokens and
    /// rings have them, too. Whoever has none keeps that of the skin.
    pub fn set_colors(&mut self, chosen: [Option<Color>; MAX_SEATS]) {
        if chosen != self.colors {
            self.colors = chosen;
            self.color_seats();
            self.fresh = true;
        }
    }

    /// Whether numbers are written with a comma, as in `1,5`.
    pub fn set_comma(&mut self, comma: bool) {
        if comma != self.fonts.comma {
            self.fonts.comma = comma;
            self.fresh = true;
        }
    }

    fn color_seats(&mut self) {
        let of = self.special.as_ref().and_then(|kind| self.skin.theme_of(kind)).unwrap_or(self.skin.theme());
        for (n, own) in self.colors.iter().enumerate() {
            (self.th.seats[n], self.th.seat_inks[n]) = own.map_or((of.seats[n], of.seat_inks[n]), |c| (c, ink_on(c)));
        }
    }

    pub fn theme(&self) -> &Theme {
        &self.th
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn set_screen(&mut self, s: Screen) {
        if s != self.screen {
            self.screen = s;
            self.renew();
        }
    }

    fn renew(&mut self) {
        self.art.files.set_screen((self.screen.w as u32, self.screen.h as u32));
        self.m = Measures::new(&self.screen, &self.th, &mut self.fonts);
        for l in &mut self.layers {
            // (everything is somewhere else now)
            (l.arranged, l.used) = (false, Id::NONE);
        }
        self.leaving = None;
        self.fresh = true;
    }

    pub fn room(&self) -> Room {
        self.screen.room(&self.th)
    }

    pub fn measures(&self) -> &Measures {
        &self.m
    }

    /// A picture of the application is there now, `w` by `h` pixels.
    pub fn picture(&mut self, pic: impl Into<Pic>, w: f32, h: f32) {
        let pic = pic.into();
        self.art.packed.forget(pic, (w, h));
        self.art.known.insert(pic, (w, h, self.now));
        self.stir();
    }

    /// The same for one that the application can make again, such as the small
    /// version of a map: people scroll through hundreds of them. When nobody has
    /// seen it for a while and there are many it is taken away (`take_large`), and
    /// asked for once more when somebody comes back to it (`take_wanted`).
    pub fn lend(&mut self, pic: impl Into<Pic>, w: f32, h: f32) {
        let pic = pic.into();
        self.art.lent.insert(pic, (art::on_the_card(w, h), self.now));
        self.picture(pic, w, h);
    }

    /// What lies on a picture of the application, if it may be a map: where the land of some games
    /// is slanted, a frame that is filled with it shows no empty corners.
    pub fn land(&mut self, pic: impl Into<Pic>, image: &Image) {
        let pic = pic.into();
        match Slant::of(image) {
            Some(s) => _ = self.art.slants.insert(pic, s),
            None => _ = self.art.slants.remove(&pic),
        }
    }

    /// Pictures of the skin that were not ready when it was put on. They fade
    /// in, but not `at_once`.
    pub fn bring(&mut self, pictures: Vec<(Pic, Picture)>, at_once: bool) {
        let since = if at_once { f64::NEG_INFINITY } else { self.now };
        for (pic, p) in pictures {
            let (w, h) = p.size();
            self.art.known.insert(pic, (w as f32, h as f32, since));
            if !p.is_small() {
                self.art.packed.add(pic, p);
                continue;
            }
            self.art.small.insert(pic, (w * h * 4) as usize);
            // (one without pixels is known to the renderer already)
            if let Some(l) = p.unpacked() {
                self.art.files.change(files::Change::Set(pic, l));
            }
        }
        self.stir();
    }

    /// Pictures that are visible and missing, each named once. Until they
    /// come their place is kept.
    pub fn take_wanted(&mut self) -> Vec<Pic> {
        std::mem::take(&mut self.art.wanted)
    }

    /// Pictures of the pages that somebody may open next, the most urgent one last: they are asked for now
    /// (`take_wanted`), and are there when that page is.
    pub fn ahead(&mut self, pics: impl IntoIterator<Item = Pic>) {
        for pic in pics {
            if !self.art.known.contains_key(&pic) && self.art.files.size(pic).is_none() {
                self.art.want(pic);
            }
        }
    }

    /// Pictures the renderer has to know: signs, buttons, those of the skin.
    pub fn take_pictures(&mut self) -> Vec<(Pic, Image)> {
        std::mem::take(&mut self.art.fresh)
    }

    /// Large pictures that were read since the last time, and those nobody
    /// needs any more. `Renderer::take_from` does all this.
    pub fn take_large(&mut self) -> Vec<files::Change> {
        self.art.files.take()
    }

    /// A large picture of the skin that was read before (`files::read`), as in
    /// another thread while the program starts.
    pub fn give(&mut self, name: &str, picture: Large) {
        self.art.files.give(id(name), picture);
    }

    /// What this interface has on the card.
    pub fn memory(&self) -> OnCard {
        let lent = self.art.lent.values().map(|l| l.0).sum();
        let (seen, packed) = self.art.packed.bytes();
        let drawn = self.art.small.values().sum::<usize>() + seen;
        OnCard { drawn, packed, large: self.art.files.bytes(), lent, letters: self.fonts.letters() }
    }

    /// Bytes of large pictures the renderer holds, and whether one is being read.
    pub fn large(&self) -> (usize, bool) {
        (self.art.files.bytes(), self.art.files.busy())
    }

    /// The keys people pressed when asked for one (`Input::listen`).
    pub fn take_heard(&mut self) -> Vec<(usize, Heard)> {
        std::mem::take(&mut self.heard)
    }

    /// Who did something last.
    pub fn last_seat(&self) -> usize {
        self.last
    }

    /// Names of sounds and who made them.
    pub fn take_sounds(&mut self) -> Vec<(usize, String)> {
        std::mem::take(&mut self.sounds)
    }

    fn sound(&mut self, seat: usize, pick: impl Fn(&crate::theme::Sounds) -> &String) {
        let s = pick(&self.th.sounds);
        if !s.is_empty() {
            let s = s.clone();
            self.sounds.push((seat, s));
        }
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    /// How much room a line has that `write` puts down.
    pub fn line_size(&mut self, text: &str, role: Role) -> (f32, f32) {
        let l = self.fonts.lay(&Rc::from(text), false, &self.m.styles[role as usize], f32::INFINITY, 1);
        (l.w, l.h)
    }

    /// A line of text for a picture the application draws itself, in the letters of this look;
    /// `at` is its middle. Whoever draws the list needs the fonts of this one.
    pub fn write(&mut self, list: &mut List, text: &str, role: Role, at: (f32, f32), color: Color) {
        let l = self.fonts.lay(&Rc::from(text), false, &self.m.styles[role as usize], f32::INFINITY, 1);
        let (x, y) = ((at.0 - l.w / 2.0).round(), (at.1 - l.h / 2.0).round());
        let from = list.glyphs.len() as u32;
        list.glyphs.extend(l.glyphs.iter().map(|g| crate::text::Glyph { x: g.x + x, y: g.y + y, ..*g }));
        list.cmds.push(Cmd::Text { glyphs: from..list.glyphs.len() as u32, color, outline: 0.0 });
    }

    // ---- pages ----

    fn layer(&self, id: Id, kind: Rc<str>, source: Source, owner: Option<usize>, sheet: Option<Place>) -> Layer {
        let first = if let Source::Page(p) = &source { p.first } else { Id::NONE };
        Layer {
            id,
            kind,
            source,
            owner,
            sheet,
            tree: Tree::default(),
            at: Rect::default(),
            first,
            arranged: false,
            laid: false,
            painted: false,
            again: false,
            list: List::default(),
            texts: Vec::new(),
            written: Vec::new(),
            ringed: Vec::new(),
            live: None,
            unexplained: true,
            foot: (0, 0.0),
            touched: false,
            used: Id::NONE,
            memory: self.kept.get(&id).cloned().unwrap_or_default(),
            enter: None,
        }
    }

    /// Go to a page. `kind`: what a skin knows it by, for a `Page` its own.
    pub fn open(&mut self, page: Page) {
        let kind = page.kind.clone();
        self.open_as(page.id, &kind, page);
    }

    pub fn open_as(&mut self, id: Id, kind: &str, source: impl Into<Source>) {
        self.finish_typing(None);
        let from = self.layers.iter().rev().find(|l| l.sheet.is_none()).map(|l| l.kind.clone());
        let go = from.map_or(Go::Cut, |f| self.skin.go(&f, kind));
        let mut layer = self.layer(id, kind.into(), source.into(), None, None);
        let change = Change { go: if self.calm { Go::Cut } else { go }, since: self.now, back: false };
        layer.enter = Some(change);
        // the page before stays below; it is only painted while it leaves
        if let Some(top) = self.layers.iter().rposition(|l| l.sheet.is_none()) {
            self.keep(top);
            let l = &self.layers[top];
            let mut old = self.layer(l.id, l.kind.clone(), l.source.clone(), None, None);
            old.list = l.list.clone();
            (old.arranged, old.laid, old.painted) = (true, true, true);
            self.leaving = Some((old, change));
        }
        self.layers.retain(|l| l.sheet.is_none());
        self.layers.push(layer);
        self.dress();
        self.settle_all();
    }

    /// Something that lies over the page: a dialog for everybody, or the
    /// open list of one person while the others go on below.
    pub fn open_sheet(&mut self, id: impl Into<Id>, source: impl Into<Source>, owner: Option<usize>, at: Place) {
        let id = id.into();
        self.close(id);
        let mut layer = self.layer(id, "sheet".into(), source.into(), owner, Some(at));
        layer.enter = Some(Change { go: Go::Fade, since: self.now, back: false });
        self.layers.push(layer);
        self.settle_all();
    }

    /// A sheet goes there and does not appear anew. `top`: it shows something else now, from its
    /// beginning.
    pub fn place_sheet(&mut self, id: impl Into<Id>, at: Place, top: bool) {
        let id = id.into();
        if let Some(l) = self.layers.iter_mut().find(|l| l.id == id && l.sheet.is_some()) {
            (l.sheet, l.arranged) = (Some(at), false);
            if top {
                l.memory.scrolls.clear();
                l.memory.ends.clear();
            }
            self.fresh = true;
        }
    }

    /// Where a sheet lies, in pixels of the window.
    pub fn sheet_rect(&self, id: impl Into<Id>) -> Option<Rect> {
        let id = id.into();
        self.layers.iter().find(|l| l.id == id && l.sheet.is_some() && l.laid).map(|l| l.at)
    }

    /// The same page with new content. Focus and scrolling stay.
    pub fn set(&mut self, id: impl Into<Id>, source: impl Into<Source>) {
        let id = id.into();
        if let Some(l) = self.layers.iter_mut().find(|l| l.id == id) {
            l.source = source.into();
            l.arranged = false;
            self.fresh = true;
        }
    }

    /// The page shows something else now (somebody searches): whatever nobody is in begins at its top.
    pub fn to_top(&mut self) {
        let Some(l) = self.layers.iter().rposition(|l| l.sheet.is_none()) else { return };
        self.ready(l);
        let on: Vec<bool> = (0..MAX_SEATS).map(|n| self.layer_of(n) == Some(l)).collect();
        let layer = &mut self.layers[l];
        let mut within = Vec::new();
        for (here, on) in layer.memory.here.iter_mut().zip(on) {
            let mut at = here.and_then(|s| layer.tree.find(s.id)).unwrap_or(NONE);
            let mut some = Vec::new();
            while at != NONE {
                some.push(layer.tree.items[at].node.id);
                at = layer.tree.items[at].window;
            }
            if on {
                within.append(&mut some);
            } else if some.iter().any(|id| layer.memory.scrolls.contains_key(id)) {
                // whoever types on a sheet above it comes back to the beginning
                *here = None;
            }
        }
        layer.memory.scrolls.iter_mut().filter(|(id, _)| !within.contains(id)).for_each(|(_, s)| *s = Scroll::default());
        layer.memory.ends.clear();
        self.stir();
    }

    /// Take away the uppermost sheet, or else leave the page. Returns the
    /// page that is there now.
    pub fn back(&mut self) -> Option<Id> {
        self.finish_typing(None);
        if let Some(top) = self.layers.last().filter(|l| l.sheet.is_some()).map(|l| l.id) {
            self.sound(self.last, |s| &s.back);
            self.close(top);
            return Some(self.page());
        }
        let top = self.layers.iter().rposition(|l| l.sheet.is_none())?;
        if top == 0 {
            return Some(self.layers[0].id);
        }
        self.keep(top);
        let old = self.layers.remove(top);
        self.layers.retain(|l| l.sheet.is_none());
        let new = self.layers.last_mut()?;
        let go = if self.calm { Go::Cut } else { self.skin.go(&new.kind, &old.kind) };
        let change = Change { go, since: self.now, back: true };
        (new.enter, new.painted) = (Some(change), false);
        let id = new.id;
        self.leaving = Some((old, change));
        self.sound(self.last, |s| &s.back);
        self.dress();
        self.settle_all();
        Some(id)
    }

    /// Take a sheet away.
    pub fn close(&mut self, id: impl Into<Id>) {
        let id = id.into();
        let n = self.layers.len();
        self.layers.retain(|l| l.sheet.is_none() || l.id != id);
        if n != self.layers.len() {
            self.stir();
        }
    }

    /// There is no way back from the page that is open now.
    pub fn forget_below(&mut self) {
        if let Some(top) = self.layers.iter().rposition(|l| l.sheet.is_none()) {
            self.layers.drain(..top);
        }
    }

    fn keep(&mut self, l: usize) {
        self.kept.insert(self.layers[l].id, self.layers[l].memory.clone());
    }

    /// The uppermost page.
    pub fn page(&self) -> Id {
        self.layers.iter().rev().find(|l| l.sheet.is_none()).map_or(Id::NONE, |l| l.id)
    }

    pub fn is_open(&self, id: impl Into<Id>) -> bool {
        let id = id.into();
        self.layers.iter().any(|l| l.id == id)
    }

    /// While pages change: for a camera behind them.
    pub fn flight(&self) -> Option<Flight> {
        let (old, c) = self.leaving.as_ref()?;
        let t = self.part_of(c);
        let to = self.layers.iter().rev().find(|l| l.sheet.is_none())?.kind.clone();
        Some(Flight { from: old.kind.clone(), to, back: c.back, t, eased: t * t * (3.0 - 2.0 * t) })
    }

    fn part_of(&self, c: &Change) -> f32 {
        if self.th.travel <= 0.0 || c.go == Go::Cut { 1.0 } else { ((self.now - c.since) as f32 / self.th.travel).clamp(0.0, 1.0) }
    }

    /// The application has to draw what is behind the page.
    pub fn live(&self) -> bool {
        let live = |l: &Layer| matches!(self.backdrop(l), Backdrop::Live | Backdrop::Clear | Backdrop::Over(_));
        self.layers.iter().rev().find(|l| l.sheet.is_none()).is_none_or(live) || self.leaving.as_ref().is_some_and(|l| live(&l.0))
    }

    /// Where the page shows the match in a frame (`node::live`): the application draws it in this
    /// size and says so with [`Ui::set_live`]. `None`: not on this page, or something lies over it.
    pub fn live_at(&self) -> Option<Rect> {
        Some(self.lifted_up(self.layers.last().filter(|l| l.sheet.is_none())?.live?))
    }

    /// The renderer has the match under the name `node::LIVE`, of this size, and so much of it can
    /// be seen, 0 to 1. `None`: there is none any more. (Another picture of the same match needs
    /// no call.)
    pub fn set_live(&mut self, size: Option<(u32, u32)>, light: f32) {
        let size = size.map(|(w, h)| (w as f32, h as f32, f64::NEG_INFINITY));
        let light = if size.is_some() { light.clamp(0.0, 1.0) } else { 0.0 };
        if size == self.art.known.get(&LIVE).copied() && light == self.art.light {
            return;
        }
        match size {
            Some(s) => _ = self.art.known.insert(LIVE, s),
            None => _ = self.art.known.remove(&LIVE),
        }
        self.art.light = light;
        self.layers.iter_mut().filter(|l| l.live.is_some()).for_each(|l| l.painted = false);
    }

    fn backdrop(&self, l: &Layer) -> Backdrop {
        match &l.source {
            Source::Page(p) if &*p.kind == EMPTY => Backdrop::Live,
            Source::Page(p) => self.skin.backdrop(p),
            Source::Made(_) => self.skin.backdrop(&Page { kind: l.kind.clone(), ..Page::default() }),
        }
    }

    /// When the last picture was painted, in seconds.
    pub fn now(&self) -> f64 {
        self.now
    }

    /// A message for some seconds. The same one again stays longer, and of many the oldest go.
    pub fn notify(&mut self, text: &str, seconds: f64) {
        let until = self.now + seconds;
        match self.notes.iter_mut().find(|n| &*n.text == text) {
            Some(n) => n.until = n.until.max(until),
            None => self.notes.push(Note { text: text.into(), of: "", since: self.now, until }),
        }
        let many = self.notes.len().saturating_sub(NOTES);
        self.notes.drain(..many);
        self.sound(self.last, |s| &s.note);
        self.fresh = true;
    }

    /// How something goes on: the words of this message take the place of those before, without a sound.
    pub fn notify_of(&mut self, of: &'static str, text: &str, seconds: f64) {
        let until = self.now + seconds;
        match self.notes.iter_mut().find(|n| n.of == of) {
            Some(n) => (n.text, n.until) = (text.into(), until),
            None => self.notes.push(Note { text: text.into(), of, since: self.now, until }),
        }
        let many = self.notes.len().saturating_sub(NOTES);
        self.notes.drain(..many);
        self.fresh = true;
    }

    pub fn end_note(&mut self, of: &'static str) {
        self.notes.retain(|n| n.of != of);
        self.fresh = true;
    }

    // ---- people ----

    pub fn join(&mut self, seat: usize) {
        self.seats[seat].used = true;
        self.stir();
    }

    pub fn leave(&mut self, seat: usize) {
        self.finish_typing(Some(seat));
        self.seats[seat] = Seat::default();
        self.layers.retain(|l| l.owner != Some(seat));
        for l in &mut self.layers {
            l.memory.here[seat] = None;
        }
        self.stir();
    }

    pub fn joined(&self) -> impl Iterator<Item = usize> + '_ {
        (0..MAX_SEATS).filter(|s| self.seats[*s].used)
    }

    /// They have a mouse or a finger, so that going somewhere is not yet meaning it.
    pub fn points(&self, seat: usize) -> bool {
        self.seats.get(seat).is_some_and(|s| matches!(s.mode, Mode::Mouse | Mode::Touch))
    }

    /// Where a person is on the page they see.
    pub fn focused(&mut self, seat: usize) -> Option<Spot> {
        let l = self.layer_of(seat)?;
        self.ready(l);
        self.layers[l].memory.here[seat]
    }

    /// `id` may also be the name of a row of a long list.
    pub fn focus(&mut self, seat: usize, id: impl Into<Id>, index: usize) {
        let id = id.into();
        if let Some(l) = self.layer_of(seat) {
            self.ready(l);
            let there = self.layers[l].tree.find(id).filter(|i| self.allowed(l, *i, seat)).map(|_| Spot { id, index });
            if let Some(to) = there.or_else(|| self.named(l, seat, id)) {
                self.go_to(l, seat, to);
            }
        }
    }

    /// Where something is on the screen now, on whatever lies uppermost.
    pub fn rect(&self, id: Id) -> Option<Rect> {
        (0..self.layers.len()).rev().filter(|l| self.is_seen(*l)).find_map(|l| Some(self.lifted_up(self.target(l, self.layers[l].tree.find(id)?))))
    }

    /// Every box, text and picture of what lies uppermost, what it is, and where: to compare two looks.
    pub fn boxes(&self) -> Vec<(String, Rect)> {
        let Some(l) = (0..self.layers.len()).rev().find(|l| self.is_seen(*l)) else { return Vec::new() };
        let all = self.layers[l].tree.items.iter().enumerate().filter(|(_, it)| !it.gone);
        let named = all.filter_map(|(i, it)| {
            let what = match (&it.node.plate, &it.node.kind) {
                (Some(p), _) => format!("{p:?}"),
                (None, Kind::Text(t)) => format!("{:?} {:?}", t.role, t.text),
                (None, Kind::Picture { .. }) => "Picture".to_string(),
                _ => return None,
            };
            let (x, y) = self.shift(l, i);
            Some((what, it.rect.shift(x, y)))
        });
        named.collect()
    }

    /// Everything in view that can be pressed on what lies uppermost, and where. Rows of a list
    /// by their own names.
    pub fn places(&self) -> Vec<(Id, Rect)> {
        let Some(l) = (0..self.layers.len()).rev().find(|l| self.is_seen(*l)) else { return Vec::new() };
        let t = &self.layers[l].tree;
        let mut out = Vec::new();
        for (i, it) in t.items.iter().enumerate().filter(|(_, it)| it.can_focus()) {
            let mut view = self.seen_in(l, i);
            if matches!(it.node.kind, Kind::Rows(_)) {
                // (a list is a window itself: its other rows wait above and below it)
                let (x, y) = self.shift(l, i);
                view = view.cut(&it.view.shift(x, y));
            }
            let mut take = |id: Id, r: Rect| {
                let (x, y) = r.center();
                if view.contains(x, y) {
                    out.push((id, self.lifted_up(r)));
                }
            };
            match &it.node.kind {
                Kind::Rows(r) => {
                    let row = |n: usize| Some((*r.ids.get(n)?, self.spot_rect(l, Spot { id: it.node.id, index: n })?));
                    (0..r.count).filter_map(row).for_each(|(id, r)| take(id, r));
                }
                _ => take(it.node.id, self.target(l, i)),
            }
        }
        out
    }

    /// The page that lies uppermost, as it was given: what it offers in any look.
    pub fn offers(&self) -> Option<&Page> {
        self.layers.iter().rev().find_map(|l| if let Source::Page(p) = &l.source { Some(p) } else { None })
    }

    /// All blocks that stand on what is open now, with the rows of lists that have been seen: for
    /// whoever wants to know what a page is made of (the catalogue).
    pub fn blocks(&self) -> Vec<&Node> {
        fn of<'a>(t: &'a Tree, out: &mut Vec<&'a Node>) {
            for i in t.items.iter().filter(|i| !i.gone) {
                out.push(&i.node);
                i.rows.values().for_each(|t| of(t, out));
            }
        }
        let mut out = Vec::new();
        self.layers.iter().for_each(|l| of(&l.tree, &mut out));
        out
    }

    /// The fields of what lies uppermost, also those further down.
    pub fn fields(&self) -> Vec<Id> {
        let Some(l) = (0..self.layers.len()).rev().find(|l| self.is_seen(*l)) else { return Vec::new() };
        let all = self.layers[l].tree.items.iter().filter(|i| matches!(i.node.kind, Kind::Field { .. }) && i.can_focus());
        all.map(|i| i.node.id).collect()
    }

    /// Where something of the interface is: plates and whatever can be used, the outermost only.
    /// Beside them lies what the application draws there (`Backdrop::Clear`). A sheet for
    /// everybody covers everything.
    pub fn panels(&self) -> Vec<Rect> {
        let mut out: Vec<Rect> = Vec::new();
        for l in (0..self.layers.len()).filter(|l| self.is_seen(*l)) {
            if self.layers[l].sheet.is_some() && self.layers[l].owner.is_none() {
                return vec![self.m.screen];
            }
            for (i, it) in self.layers[l].tree.items.iter().enumerate() {
                if !it.gone && (it.node.plate.is_some() || it.can_focus()) {
                    let (dx, dy) = self.shift(l, i);
                    let r = self.lifted_up(it.rect.shift(dx, dy).cut(&self.seen_in(l, i)));
                    if r.w > 0.0 && r.h > 0.0 && !out.iter().any(|o| o.cut(&r) == r) {
                        out.push(r);
                    }
                }
            }
        }
        out
    }

    /// The page or sheet a person acts on.
    fn layer_of(&self, seat: usize) -> Option<usize> {
        self.layers.iter().rposition(|l| l.owner.is_none_or(|o| o == seat))
    }

    /// Paint everything again.
    fn stir(&mut self) {
        for l in &mut self.layers {
            l.painted = false;
        }
        self.fresh = true;
    }

    // ---- layout ----

    fn settle_all(&mut self) {
        self.stir();
        for l in 0..self.layers.len() {
            if self.is_seen(l) {
                self.ready(l);
            }
        }
    }

    fn is_seen(&self, l: usize) -> bool {
        self.layers.iter().rposition(|l| l.sheet.is_none()).is_none_or(|base| l >= base)
    }

    /// How a page is told about its help (`Page::told`). Sheets use the strip of the page below.
    fn told(&self, l: usize) -> Option<&Told> {
        match &self.layers[l] {
            Layer { source: Source::Page(p), sheet: None, .. } => p.told.as_ref(),
            _ => None,
        }
    }

    /// The page with the strip whose help is about whatever lies over it.
    fn told_below(&self, l: usize) -> Option<usize> {
        self.layers[..=l].iter().rposition(|x| x.sheet.is_none()).filter(|base| self.told(*base).is_some())
    }

    /// The screen without that strip. (The keyboard may cover it: whoever types needs the room.)
    fn area_of(&self, l: usize) -> Rect {
        let mut area = self.m.area;
        if self.layers[l].sheet.is_some_and(|at| at != Place::Bottom)
            && let Some(base) = self.told_below(l)
        {
            area.h -= self.layers[base].foot.1;
            // (in a frame it lies a little higher)
            if self.th.same_frame {
                area.h -= self.m.px(LIFTED);
            }
        }
        area
    }

    /// Always equally wide, whatever stands in it.
    fn strip(told: &Told, lines: u16, room: &Room) -> Node {
        let low = room.h < LOW;
        let more = Node::new(Kind::More { word: told.word.clone(), mouse: told.mouse.clone(), touch: told.touch.clone() });
        let all = row(vec![explain(lines).wide(), more.own(Align::Center)]).gap(30.0).pad(10.0, 0.0).plate(Plate::Bubble);
        let edge = if low { 2.0 } else { 8.0 };
        column(vec![all.width(Len::Units((room.w - 32.0).min(1720.0))).own(Align::Center)]).pad(16.0, edge).wide()
    }

    /// As many lines as the longest help of the page needs, so that the strip is always as high and
    /// every help fits, and its height.
    fn foot_of(&mut self, l: usize) -> (u16, f32) {
        let Some(told) = self.told(l).cloned() else { return (0, 0.0) };
        let mut all = vec![told.idle.clone()];
        if let Source::Page(p) = &self.layers[l].source {
            for part in &p.parts {
                match &part.body {
                    Body::Options(o) => all.extend(o.iter().map(|e| e.help.clone())),
                    Body::Items(i) => all.extend(i.items.iter().map(|i| i.help.clone())),
                    Body::Pick(k) => all.push(k.help.clone()),
                    _ => {}
                }
            }
        }
        all.retain(|t| !t.is_empty());
        let (area, room) = (self.m.area, self.room());
        // (not one line here and two on the next part of the page, unless every line counts)
        let mut n = if room.h < LOW { 1 } else { 2 };
        loop {
            let mut tree = Tree::new(Self::strip(&told, n, &room));
            let mut lay = Lay { t: &mut tree, fonts: &mut self.fonts, th: &self.th, m: &self.m };
            let high = lay.wanted((area.w, area.h)).1;
            lay.run(Rect::new(0.0, 0.0, area.w, high));
            let w = tree.items.iter().find(|i| matches!(i.node.kind, Kind::Explain { .. })).map_or(0.0, |i| i.inner().w);
            let styles = [Role::Body, Role::Note].map(|r| self.m.styles[r as usize]);
            if n == 5 || all.iter().all(|t| styles.iter().any(|s| self.fonts.lay(t, false, s, w, n).fits)) {
                return (n, high);
            }
            n += 1;
        }
    }

    fn arrange(&self, l: usize) -> Node {
        self.with_strip(l, self.arrange_page(l, 0.0))
    }

    fn with_strip(&self, l: usize, mut node: Node) -> Node {
        let Some(told) = self.told(l) else { return node };
        (node.w, node.h) = (Len::Fill(1.0), Len::Fill(1.0));
        let (lines, high) = self.layers[l].foot;
        let room = self.room();
        let mut strip = Self::strip(told, lines, &room);
        let high = high / self.m.k;
        let ground = if self.special.is_none() { self.skin.ground(&Room { h: room.h - high, ..room }, high) } else { None };
        if let Some(n) = ground {
            strip = stack(vec![n, strip]);
        } else if self.th.same_frame
            && let [frame] = &mut node.kids[..]
            && frame.plate == Some(Plate::Panel)
        {
            // the frame goes on behind the help, so that it is as large as on a page without
            let rim = self.th.look(Plate::Panel).pad_y + frame.pad.bottom;
            frame.pad.bottom += high;
            strip.pad.bottom += node.pad.bottom + rim / 2.0;
            return stack(vec![node, strip.anchor(0.5, 1.0)]).fill();
        }
        column(vec![node, strip]).gap(0.0).fill()
    }

    /// Where the name of the program is, if the picture behind a plain first page has it.
    fn painted_name(&self, p: &Page, room: &Room) -> Option<Rect> {
        if !self.th.painted_name || !p.is_plain() {
            return None;
        }
        let Backdrop::Scene(s) = self.skin.backdrop(p) else { return None };
        let l = s.layouts.get(s.choose(&self.room()).unwrap_or_else(|| s.nearest(self.m.screen)))?;
        Some(l.cover(room.screen).rect(l.named?))
    }

    /// The same on the screen, for the page that is open.
    pub fn name_behind(&self) -> Option<Rect> {
        let page = |l: &Layer| if let Source::Page(p) = &l.source { Some(p.clone()) } else { None };
        let (p, room) = (self.layers.iter().rev().find_map(page)?, self.room());
        let (r, k) = (self.painted_name(&p, &room)?, self.screen.w / room.screen.w);
        Some(Rect::new((r.x - room.screen.x) * k, (r.y - room.screen.y) * k, r.w * k, r.h * k))
    }

    /// `beside`: so much of the width is taken by a bar.
    fn arrange_page(&self, l: usize, beside: f32) -> Node {
        let (mut room, layer) = (self.room(), &self.layers[l]);
        room.w -= beside / self.m.k;
        room.h -= (self.m.area.h - self.area_of(l).h + layer.foot.1) / self.m.k;
        let mut node = match &layer.source {
            Source::Page(p) if &*p.kind == EMPTY => space(),
            Source::Page(p) => {
                // (on a phone without a controller their place would stay empty)
                let bare = self.screen.touch && !self.buttons && !p.hints.is_empty();
                let own = (bare || !p.opens.is_empty()).then(|| {
                    let hints = if bare { Vec::new() } else { p.hints.clone() };
                    Page { hints, ..p.clone() }.with_room_for_signs()
                });
                let p = own.as_ref().unwrap_or(p);
                room.named = self.painted_name(p, &room);
                let mut node = self.skin.arrange(p, &room).unwrap_or_else(|| standard(p, &room, &self.th));
                if !p.opens.is_empty() {
                    node.open_with(&p.opens);
                }
                let items = p.parts.iter().filter_map(|p| if let Body::Items(l) = &p.body { Some(&l.items) } else { None });
                let marks: Rc<[(Id, Sign)]> = items.flat_map(|l| l.iter()).filter_map(|i| Some((i.id, i.mark?))).collect();
                if !marks.is_empty() {
                    node.mark(&marks);
                }
                node
            }
            Source::Made(f) => f(&room, &self.th),
        };
        if layer.sheet.is_some() && node.plate.is_none() {
            node.plate = Some(Plate::Sheet);
        }
        node
    }

    /// Arrange and lay out a page if something has changed.
    fn ready(&mut self, l: usize) {
        let held = if self.layers[l].arranged { None } else { self.used_at(l) };
        if !self.layers[l].arranged {
            self.layers[l].foot = self.foot_of(l);
            let node = self.arrange(l);
            let layer = &mut self.layers[l];
            layer.tree = std::mem::take(&mut layer.tree).again(node);
            (layer.arranged, layer.laid) = (true, false);
            if let Source::Page(p) = &layer.source {
                layer.first = p.first;
            }
            self.work.arranged += 1;
        }
        if self.layers[l].laid || self.layers[l].tree.items.is_empty() {
            return;
        }
        let area = self.area_of(l);
        let place = self.layers[l].sheet;
        let mut tree = std::mem::take(&mut self.layers[l].tree);
        // a page that fills the window by itself, shown as a sheet: only the
        // paper around it is too much, and that can go
        if place.is_some() && self.too_high(&mut tree, area, true) {
            let mut node = self.arrange(l);
            let (rim, depth) = self.th.box_of(&node).map_or((0.0, 0.0), |b| (if node.tight { 0.0 } else { b.pad_y }, b.depth));
            (node.pad.top, node.pad.bottom) = (node.pad.top - rim, node.pad.bottom - rim - depth);
            tree = tree.again(node);
        }
        // more than there is room for, whatever the arrangement does: then all
        // of it is a window
        if self.too_high(&mut tree, area, place.is_some()) {
            // (what counts with the whole width would stick out beside the bar; a sheet is as wide as
            // it likes)
            let mut node = self.arrange_page(l, if place.is_none() { self.m.bar + self.m.px(8.0) + 1.0 } else { 0.0 });
            let plate = node.plate.take();
            let mut all = column(vec![scroll(WHOLE, node).height(Len::Fill(1.0))]).fill();
            if place.is_some() {
                (all.plate, all.w, all.h) = (plate, Len::Fit, Len::Units(area.h / self.m.k));
            }
            tree = tree.again(self.with_strip(l, all));
        }
        let mut lay = Lay { t: &mut tree, fonts: &mut self.fonts, th: &self.th, m: &self.m };
        let at = match place {
            None => area,
            Some(p) => {
                let (w, h) = lay.wanted((area.w, area.h));
                drop(lay);
                let at = self.sheet_at(l, p, w, h);
                lay = Lay { t: &mut tree, fonts: &mut self.fonts, th: &self.th, m: &self.m };
                at
            }
        };
        lay.run(at);
        let layer = &mut self.layers[l];
        layer.tree = tree;
        layer.at = at;
        (layer.laid, layer.painted) = (true, false);
        layer.live = layer.tree.items.iter().find(|i| matches!(i.node.kind, Kind::Picture { pic: LIVE, .. })).map(|i| i.rect);
        self.work.laid += 1;
        self.fresh = true;
        let layer = &mut self.layers[l];
        for i in &layer.tree.items {
            if i.is_window() {
                let s = layer.memory.scrolls.entry(i.node.id).or_default();
                if i.node.ends {
                    let most = (i.size.1 - i.view.h).max(0.0);
                    s.keep_end(layer.memory.ends.insert(i.node.id, most), most);
                }
                s.limit(i.view, i.size);
            }
        }
        if let Some(y) = held {
            self.hold(l, y);
        }
        self.mend(l);
    }

    /// Where on the screen what was used last is, if it is in a window and can be seen.
    fn used_at(&self, l: usize) -> Option<f32> {
        let t = &self.layers[l].tree;
        let i = t.find(self.layers[l].used).filter(|i| t.items[*i].window != NONE)?;
        let (x, y) = self.shift(l, i);
        let r = t.items[i].rect.shift(x, y);
        self.seen_in(l, i).overlaps(&r, 1.0).then_some(r.y)
    }

    /// It is there again, as far as its window can be moved: whoever presses the same place twice means the
    /// same thing.
    fn hold(&mut self, l: usize, y: f32) {
        let t = &self.layers[l].tree;
        let Some(i) = t.find(self.layers[l].used).filter(|i| t.items[*i].window != NONE) else { return };
        let by = t.items[i].rect.y + self.shift(l, i).1 - y;
        let layer = &mut self.layers[l];
        let it = &layer.tree.items[layer.tree.items[i].window];
        // (less than a pixel is no more than how it is rounded)
        if by.abs() < 1.0 || it.node.ends || !matches!(it.node.kind, Kind::Scroll { across: false }) {
            return;
        }
        let s = layer.memory.scrolls.entry(it.node.id).or_default();
        (s.at.1, s.to.1) = (s.at.1 + by, s.to.1 + by);
        s.limit(it.view, it.size);
    }

    /// It needs more height than the window has.
    fn too_high(&mut self, tree: &mut Tree, area: Rect, sheet: bool) -> bool {
        let mut lay = Lay { t: tree, fonts: &mut self.fonts, th: &self.th, m: &self.m };
        let w = lay.wanted((area.w, area.h)).0;
        lay.height(0, if sheet { w } else { area.w }) > area.h + 0.5
    }

    fn sheet_at(&self, l: usize, p: Place, w: f32, h: f32) -> Rect {
        let area = self.area_of(l);
        match p {
            Place::Center => area.anchor(w, h, 0.5, 0.5),
            Place::Bottom => {
                // several next to and above each other
                let n = self.layers[..l].iter().filter(|x| x.sheet == Some(Place::Bottom)).count();
                let all = self.layers.iter().filter(|x| x.sheet == Some(Place::Bottom)).count();
                let gap = self.m.gap;
                let cols = (((area.w + gap) / (w + gap)) as usize).clamp(1, all.max(1));
                let row = area.anchor(cols as f32 * (w + gap) - gap, h, 0.5, 1.0);
                let y = (row.y - (n / cols) as f32 * (h + gap)).max(area.y);
                Rect::new(row.x + (n % cols) as f32 * (w + gap), y, w, h)
            }
            Place::At(id) => {
                let found = self.layers[..l].iter().enumerate().rev().find_map(|(k, x)| x.tree.find(id).map(|i| self.target(k, i)));
                let Some(r) = found else { return area.anchor(w, h, 0.5, 0.5) };
                let gap = self.m.px(6.0);
                let below = r.bottom() + gap + h <= area.bottom();
                let above = r.y - gap - h >= area.y;
                let y = if below || !above { r.bottom() + gap } else { r.y - gap - h };
                Rect::new(r.x.min(area.right() - w).max(area.x), y.min(area.bottom() - h).max(area.y), w, h)
            }
            Place::Beside(r) => {
                let gap = self.m.px(12.0);
                let x = match (r.right() + gap, r.x - gap - w) {
                    (right, _) if right + w <= area.right() => right,
                    (_, left) if left >= area.x => left,
                    _ => (area.right() - w).max(area.x),
                };
                Rect::new(x, r.y.min(area.bottom() - h).max(area.y), w, h)
            }
        }
    }

    // ---- where things are ----

    /// How far the windows around an item are scrolled.
    fn shift(&self, l: usize, i: usize) -> (f32, f32) {
        let layer = &self.layers[l];
        let (mut x, mut y, mut w) = (0.0, 0.0, layer.tree.items[i].window);
        while w != NONE {
            if let Some(s) = layer.memory.scrolls.get(&layer.tree.items[w].node.id) {
                (x, y) = (x - s.at.0.round(), y - s.at.1.round());
            }
            w = layer.tree.items[w].window;
        }
        (x, y)
    }

    /// What is marked for an item, on the screen.
    fn target(&self, l: usize, i: usize) -> Rect {
        let (x, y) = self.shift(l, i);
        let t = &self.layers[l].tree;
        t.items[t.items[i].target].rect.shift(x, y)
    }

    /// The same for a row in a list.
    fn spot_rect(&self, l: usize, s: Spot) -> Option<Rect> {
        let layer = &self.layers[l];
        let i = layer.tree.find(s.id)?;
        let it = &layer.tree.items[i];
        if !matches!(it.node.kind, Kind::Rows(_)) {
            return Some(self.target(l, i));
        }
        let (x, y) = self.shift(l, i);
        let at = layer.memory.scrolls.get(&s.id).map_or(0.0, |s| s.at.1.round());
        Some(self.row_rect(l, i, s.index).shift(x, y - at))
    }

    /// Of a row, without scrolling.
    fn row_rect(&self, l: usize, i: usize, n: usize) -> Rect {
        let it = &self.layers[l].tree.items[i];
        let gap = it.node.gap.map_or(self.m.gap, |g| self.m.px(g));
        let (c, r) = (n % it.cols.max(1), n / it.cols.max(1));
        Rect::new(it.view.x + c as f32 * it.step.0, it.view.y + r as f32 * it.step.1, it.step.0 - gap, it.step.1 - gap)
    }

    /// The part of the screen an item can be seen in.
    fn seen_in(&self, l: usize, i: usize) -> Rect {
        let t = &self.layers[l].tree;
        let (mut r, mut w) = (self.m.screen, t.items[i].window);
        while w != NONE {
            let (x, y) = self.shift(l, w);
            r = r.cut(&t.items[w].view.shift(x, y));
            w = t.items[w].window;
        }
        r
    }

    /// Where the words of a page stand that are not on something of `others`, and what nothing should cover: its headings,
    /// and a map or another picture shown as a whole, which people look at while they choose what it is to be like.
    fn words(&self, l: usize, others: &[Rect]) -> Vec<(Rect, bool)> {
        let mut out = Vec::new();
        for (i, it) in self.layers[l].tree.items.iter().enumerate() {
            let open = match &it.node.kind {
                Kind::Text(t) if !t.text.is_empty() => matches!(t.role, Role::Title | Role::Head),
                Kind::Picture { fit: Fit::Land, .. } => true,
                // (not the small ones beside a name)
                Kind::Picture { fit: Fit::Whole, .. } if it.rect.w.min(it.rect.h) >= self.m.px(100.0) => true,
                _ => continue,
            };
            if !it.gone {
                let (dx, dy) = self.shift(l, i);
                let r = it.rect.shift(dx, dy).cut(&self.seen_in(l, i));
                if r.w > 0.0 && r.h > 0.0 && !others.iter().any(|o| o.cut(&r) == r) {
                    out.push((r, open));
                }
            }
        }
        out
    }

    fn allowed(&self, l: usize, i: usize, seat: usize) -> bool {
        let it = &self.layers[l].tree.items[i];
        it.can_focus() && it.owner.is_none_or(|o| o == seat)
    }

    // ---- focus ----

    /// After a change: whoever stood on something that is gone gets a place.
    fn mend(&mut self, l: usize) {
        for seat in 0..MAX_SEATS {
            if !self.seats[seat].used {
                continue;
            }
            let layer = &self.layers[l];
            if layer.owner.is_some_and(|o| o != seat) {
                continue;
            }
            if let Some(s) = layer.memory.here[seat]
                && let Some(i) = layer.tree.find(s.id)
                && self.allowed(l, i, seat)
            {
                if let Kind::Rows(r) = &self.layers[l].tree.items[i].node.kind {
                    // the same row may be somewhere else now
                    let name = self.layers[l].memory.item[seat];
                    let index = r.ids.iter().position(|x| *x == name && !name.is_none()).unwrap_or(s.index.min(r.count - 1));
                    self.layers[l].memory.here[seat] = Some(Spot { index, ..s });
                    if index != s.index {
                        self.reveal(l, Spot { index, ..s });
                    }
                }
                continue;
            }
            let was = self.layers[l].memory.here[seat].is_some();
            let spot = self.named(l, seat, self.layers[l].memory.item[seat]).or_else(|| {
                if was { self.close_to(l, seat, self.layers[l].memory.rect[seat]) } else { self.beginning(l, seat) }
            });
            self.layers[l].memory.here[seat] = None;
            if let Some(s) = spot {
                self.set_here(l, seat, s);
                self.reveal(l, s);
            }
        }
    }

    /// Where something of this name is, alone or in a list.
    fn named(&self, l: usize, seat: usize, name: Id) -> Option<Spot> {
        if name.is_none() {
            return None;
        }
        let t = &self.layers[l].tree;
        if let Some(i) = t.find(name).filter(|i| self.allowed(l, *i, seat)) {
            return Some(Spot { id: t.items[i].node.id, index: 0 });
        }
        t.items.iter().enumerate().find_map(|(i, it)| match &it.node.kind {
            Kind::Rows(r) if self.allowed(l, i, seat) => {
                r.ids.iter().position(|x| *x == name).map(|index| Spot { id: it.node.id, index })
            }
            _ => None,
        })
    }

    fn beginning(&self, l: usize, seat: usize) -> Option<Spot> {
        let t = &self.layers[l].tree;
        let free = |i: &usize| self.allowed(l, *i, seat);
        let first = self.named(l, seat, self.layers[l].first);
        let first = first.or_else(|| (0..t.items.len()).filter(free).find(|i| t.items[*i].node.seat == Some(seat)).map(|i| self.entered(l, i)));
        let first = first.or_else(|| (0..t.items.len()).filter(free).find(|i| t.items[*i].node.first).map(|i| self.entered(l, i)));
        let first = first.or_else(|| {
            let back = |i: &usize| t.items[*i].node.key == Some(Action::Back);
            (0..t.items.len()).filter(free).find(|i| !back(i)).map(|i| self.entered(l, i))
        });
        first.or_else(|| (0..t.items.len()).find(free).map(|i| self.entered(l, i)))
    }

    /// An item as a place to be: in a list, at what is chosen.
    fn entered(&self, l: usize, i: usize) -> Spot {
        let n = &self.layers[l].tree.items[i].node;
        let index = if let Kind::Rows(r) = &n.kind { r.chosen.unwrap_or(0).min(r.count.saturating_sub(1)) } else { 0 };
        Spot { id: n.id, index }
    }

    fn close_to(&self, l: usize, seat: usize, r: Rect) -> Option<Spot> {
        let all = self.candidates(l, seat, NONE);
        let i = focus::nearest(r, all.into_iter())?;
        Some(self.enter(l, i, seat, r))
    }

    /// Everything a person can go to. What is scrolled out of sight only
    /// counts in the windows around `from`; but of a window with nothing else in
    /// sight, such as a long text that leads on at its end, the nearest thing
    /// stands for all of it.
    fn candidates(&self, l: usize, seat: usize, from: usize) -> Vec<(usize, Rect)> {
        let t = &self.layers[l].tree;
        let mut out = Vec::new();
        // window, how far away, what, where the window is
        let mut hidden: Vec<(usize, f32, usize, Rect)> = Vec::new();
        for i in 0..t.items.len() {
            if !self.allowed(l, i, seat) {
                continue;
            }
            let r = self.target(l, i);
            let mut w = t.items[i].window;
            let (mut c, mut hides) = (r.center(), None);
            let mut seen = true;
            while w != NONE && seen {
                if from == NONE || !t.is_inside(from, w) {
                    let (x, y) = self.shift(l, w);
                    let view = t.items[w].view.shift(x, y);
                    if !view.contains(c.0, c.1) {
                        // (a window that is out of sight itself)
                        seen = hides.is_none();
                        hides = Some((w, focus::away(view, c), view));
                        c = view.center();
                    }
                }
                w = t.items[w].window;
            }
            match hides {
                _ if !seen => {}
                None => out.push((i, r)),
                Some((w, far, view)) => match hidden.iter_mut().find(|h| h.0 == w) {
                    Some(h) if h.1 <= far => {}
                    Some(h) => (h.1, h.2) = (far, i),
                    None => hidden.push((w, far, i, view)),
                },
            }
        }
        hidden.retain(|h| !out.iter().any(|o| t.is_inside(o.0, h.0)));
        out.extend(hidden.into_iter().map(|h| (h.2, h.3)));
        out
    }

    /// Coming from `from`: which row of a list, or what was left in a group.
    fn enter(&self, l: usize, i: usize, seat: usize, from: Rect) -> Spot {
        let layer = &self.layers[l];
        let it = &layer.tree.items[i];
        let id = it.node.id;
        let Kind::Rows(r) = &it.node.kind else { return Spot { id, index: 0 } };
        let (x, y) = self.shift(l, i);
        let view = it.view.shift(x, y);
        let seen = |index: usize| {
            let r = self.spot_rect(l, Spot { id, index }).unwrap_or_default().center();
            view.contains(r.0, r.1)
        };
        if let Some(n) = layer.memory.rows.get(&(id, seat)).filter(|n| **n < r.count && seen(**n)) {
            return Spot { id, index: *n };
        }
        let at = layer.memory.scrolls.get(&id).map_or(0.0, |s| s.at.1);
        let first = (at / it.step.1.max(1.0)) as usize * it.cols;
        let rows = (view.h / it.step.1.max(1.0)) as usize + 2;
        let all = (first..(first + rows * it.cols).min(r.count)).filter(|n| seen(*n));
        let index = focus::nearest(from, all.map(|n| (n, self.spot_rect(l, Spot { id, index: n }).unwrap_or_default())));
        Spot { id, index: index.unwrap_or(first.min(r.count - 1)) }
    }

    fn set_here(&mut self, l: usize, seat: usize, s: Spot) {
        let rect = self.spot_rect(l, s).unwrap_or_default();
        if self.layers[l].memory.here[seat] != Some(s) {
            self.event(l, seat, s, What::Focus);
        }
        let layer = &mut self.layers[l];
        layer.memory.here[seat] = Some(s);
        layer.memory.rect[seat] = rect;
        layer.memory.item[seat] = s.id;
        let Some(mut i) = layer.tree.find(s.id) else { return };
        if let Kind::Rows(r) = &layer.tree.items[i].node.kind {
            layer.memory.item[seat] = r.ids.get(s.index).copied().unwrap_or(Id::NONE);
            layer.memory.rows.insert((s.id, seat), s.index);
        }
        while layer.tree.items[i].group != NONE {
            i = layer.tree.items[i].group;
            layer.memory.groups.insert((group_id(&layer.tree, i), seat), s);
        }
        self.seats[seat].since = self.now;
    }

    /// Move somebody and show where they are.
    fn go_to(&mut self, l: usize, seat: usize, s: Spot) {
        if self.layers[l].memory.here[seat] != Some(s) {
            self.set_here(l, seat, s);
            self.sound(seat, |s| &s.focus);
        }
        self.reveal(l, s);
        self.stir();
    }

    /// Scroll so that a place can be seen.
    fn reveal(&mut self, l: usize, s: Spot) {
        let Some(mut i) = self.layers[l].tree.find(s.id) else { return };
        let mut r = {
            let t = &self.layers[l].tree;
            t.items[t.items[i].target].rect
        };
        let rim = self.m.target * 0.75;
        if matches!(self.layers[l].tree.items[i].node.kind, Kind::Rows(_)) {
            r = self.row_rect(l, i, s.index);
            // cards of which whole rows fill the window are not cut
            let it = &self.layers[l].tree.items[i];
            let gap = it.step.1 - r.h;
            let rest = (it.view.h + gap) % it.step.1;
            let whole = it.cols > 1 && it.view.h >= r.h && rest < 2.0 * gap + 1.0;
            self.scroll_to(l, i, r, if whole { 0.0 } else { rim });
            r = self.layers[l].tree.items[i].rect;
        }
        while self.layers[l].tree.items[i].window != NONE {
            i = self.layers[l].tree.items[i].window;
            self.scroll_to(l, i, self.with_title(l, i, r), rim);
            r = self.layers[l].tree.items[i].rect;
        }
    }

    /// Nobody can go to what stands above the first thing in a window, such as its title: with
    /// this thing as much of it is seen as there is room for.
    fn with_title(&self, l: usize, window: usize, r: Rect) -> Rect {
        let t = &self.layers[l].tree;
        let it = &t.items[window];
        let above = |i: usize| i != window && t.items[i].can_focus() && t.items[i].rect.bottom() <= r.y + 1.0;
        if !matches!(it.node.kind, Kind::Scroll { across: false }) || t.inside(window).any(above) {
            return r;
        }
        let top = it.view.y.max(r.bottom() - it.view.h + 1.0).min(r.y);
        Rect { y: top, h: r.bottom() - top, ..r }
    }

    fn scroll_to(&mut self, l: usize, window: usize, r: Rect, rim: f32) {
        let layer = &mut self.layers[l];
        let it = &layer.tree.items[window];
        let s = layer.memory.scrolls.entry(it.node.id).or_default();
        s.show(r.shift(-it.view.x, -it.view.y), it.view, rim);
        s.limit(it.view, it.size);
        if self.calm {
            s.at = s.to;
        }
    }

    /// Where the page itself says that a push leads (`Node::ways`). Over things
    /// that cannot be used now it goes on in the same direction.
    fn led(&self, l: usize, seat: usize, from: Spot, rect: Rect, dir: Dir) -> Option<Spot> {
        let t = &self.layers[l].tree;
        let n = DIRS.iter().position(|d| *d == dir)?;
        let mut at = t.find(from.id)?;
        for _ in 0..t.items.len() {
            let to = t.items[at].node.ways[n];
            if to.is_none() {
                return None;
            }
            if let Some(i) = t.find(to).filter(|i| self.allowed(l, *i, seat)) {
                return Some(self.enter(l, i, seat, rect)).filter(|s| *s != from);
            }
            if let Some(s) = self.named(l, seat, to) {
                return Some(s).filter(|s| *s != from);
            }
            if let Some(b) = self.box_of(l, to) {
                let all = self.candidates(l, seat, NONE).into_iter().filter(|c| t.is_inside(c.0, b));
                return focus::nearest(rect, all).map(|i| self.enter(l, i, seat, rect));
            }
            // (nobody can go there now: on, the same way)
            at = t.find(to)?;
        }
        None
    }

    /// What stands in this box of the scene.
    fn box_of(&self, l: usize, name: Id) -> Option<usize> {
        self.layers[l].tree.items.iter().find_map(|it| match &it.node.kind {
            Kind::Scene(s) => it.kids.get(s.at.iter().position(|a| *a == name)?).copied(),
            _ => None,
        })
    }

    /// Where a push in this direction leads.
    pub fn neighbour(&self, l: usize, seat: usize, from: Spot, dir: Dir, repeated: bool) -> Option<Spot> {
        let t = &self.layers[l].tree;
        let i = t.find(from.id)?;
        let rect = self.spot_rect(l, from)?;
        if let Some(to) = self.led(l, seat, from, rect, dir) {
            return Some(to);
        }
        let aim = self.seats[seat].aim.filter(|a| a.0 == matches!(dir, Dir::Up | Dir::Down)).map(|a| a.1);
        if let Kind::Rows(r) = &t.items[i].node.kind {
            let (n, cols) = (from.index, t.items[i].cols.max(1));
            let to = match dir {
                Dir::Up => n.checked_sub(cols),
                Dir::Down if n + cols < r.count => Some(n + cols),
                // the last row may be shorter
                Dir::Down if n / cols < (r.count - 1) / cols => Some(r.count - 1),
                Dir::Left if n % cols > 0 => Some(n - 1),
                Dir::Right if n % cols + 1 < cols && n + 1 < r.count => Some(n + 1),
                _ => None,
            };
            if let Some(index) = to {
                return Some(Spot { index, ..from });
            }
            if repeated {
                return None;
            }
        }
        let mut all = self.candidates(l, seat, i);
        all.retain(|c| c.0 != i);
        // first inside the groups and windows around it, from the inside out
        let mut scope = i;
        let mut found;
        let mut wrapping = None;
        loop {
            scope = t.items[scope].parent;
            let root = scope == NONE;
            let grouped = !root && (t.items[scope].node.group || t.items[scope].is_window());
            if !root && !grouped {
                continue;
            }
            let inside = all.iter().copied().filter(|c| root || t.is_inside(c.0, scope));
            found = focus::next(rect, dir, aim, true, inside);
            if found.is_some() || root {
                break;
            }
            if t.items[scope].node.wraps && wrapping.is_none() {
                wrapping = Some(scope);
            }
            // who holds the button down stops at the end of a list
            if repeated {
                return None;
            }
        }
        if found.is_none()
            && let Some(g) = wrapping
        {
            // from the other end
            let far = match dir {
                Dir::Up | Dir::Down => rect.shift(0.0, if dir == Dir::Down { -1e5 } else { 1e5 }),
                _ => rect.shift(if dir == Dir::Right { -1e5 } else { 1e5 }, 0.0),
            };
            found = focus::next(far, dir, aim, false, all.iter().copied().filter(|c| t.is_inside(c.0, g)));
        }
        let to = found.or_else(|| focus::next(rect, dir, aim, false, all.iter().copied()))?;
        // the outermost group we were not in keeps its own place
        let (mut g, mut kept) = (t.items[to].group, None);
        while g != NONE {
            if !t.is_inside(i, g) {
                kept = Some(g);
            }
            g = t.items[g].group;
        }
        if let Some(s) = kept.and_then(|g| self.layers[l].memory.groups.get(&(group_id(t, g), seat)))
            && let Some(k) = t.find(s.id)
            && all.iter().any(|c| c.0 == k)
        {
            return Some(*s);
        }
        Some(self.enter(l, to, seat, rect))
    }

    fn event(&mut self, l: usize, seat: usize, s: Spot, what: What) {
        let layer = &self.layers[l];
        let mut id = s.id;
        if let Some(i) = layer.tree.find(s.id)
            && let Kind::Rows(r) = &layer.tree.items[i].node.kind
        {
            id = r.ids.get(s.index).copied().unwrap_or(s.id);
        }
        self.events.push(Event { seat, page: layer.id, id, index: s.index, what });
    }

    /// A direction from stick, d-pad or arrow keys.
    fn step(&mut self, seat: usize, dir: Dir, repeated: bool) {
        (self.seats[seat].steps, self.seats[seat].points) = (true, false);
        let Some(l) = self.layer_of(seat) else { return };
        let Some(s) = self.layers[l].memory.here[seat] else { return };
        let Some(i) = self.layers[l].tree.find(s.id) else { return };
        let sideways = matches!(dir, Dir::Left | Dir::Right);
        if self.seats[seat].shown && self.chart(l, i).is_some() && !self.layers[l].tree.items[i].off {
            // up and down leave a chart at once
            match self.cross(seat).is_some() {
                true if !sideways => self.leave_cross(seat),
                false if sideways => self.read(l, seat, s),
                _ => {}
            }
        }
        if self.cross(seat).is_some() {
            if !repeated || self.seats[seat].push == (0.0, 0.0) {
                let by = match dir {
                    Dir::Left => (-1.0, 0.0),
                    Dir::Right => (1.0, 0.0),
                    Dir::Up => (0.0, -1.0),
                    Dir::Down => (0.0, 1.0),
                };
                self.move_cross(seat, by, CROSS_STEP);
            }
            return;
        }
        if !self.seats[seat].shown {
            // first show where they are
            self.seats[seat].shown = true;
            self.seats[seat].since = self.now;
            self.reveal(l, s);
            return self.stir();
        }
        // scrolled away with the other stick: go on from what is in sight
        if let Some(r) = self.spot_rect(l, s) {
            let seen = self.window_view(l, i);
            let (x, y) = r.center();
            if !seen.contains(x, y) && self.resting(l, i) {
                let clamped = Rect::new(x.clamp(seen.x, seen.right()), y.clamp(seen.y, seen.bottom()), 0.0, 0.0);
                if matches!(self.layers[l].tree.items[i].node.kind, Kind::Rows(_)) {
                    self.layers[l].memory.rows.remove(&(s.id, seat));
                    let to = self.enter(l, i, seat, clamped);
                    return self.go_to(l, seat, to);
                }
                if let Some(to) = self.close_to(l, seat, clamped) {
                    return self.go_to(l, seat, to);
                }
            }
        }
        let next = self.neighbour(l, seat, s, dir, repeated);
        let side = matches!(dir, Dir::Left | Dir::Right);
        if side {
            let by = if dir == Dir::Right { 1 } else { -1 };
            // a slider goes faster the longer it is held
            let on = if repeated { self.seats[seat].held_on.saturating_add(1) } else { 0 };
            self.seats[seat].held_on = on;
            let by = match &self.layers[l].tree.items[i].node.kind {
                Kind::Slider { from, to, step, .. } if *step > 0.0 => {
                    let most = ((to - from).abs() / step / 20.0).max(1.0) as i32;
                    by * [1i32, 2, 5, 10][usize::from(on / 10).min(3)].min(most)
                }
                _ => by,
            };
            if let Some(what) = self.turned(l, i, by, false) {
                self.sound(seat, |s| &s.change);
                return self.event(l, seat, s, what);
            }
            // at its end nothing happens: neither from the other end again, nor on to what stands beside it
            // (unless there is no other way to that, then a new push goes there)
            if self.keeps_sideways(l, i) && (repeated || next.is_none_or(|to| self.is_led_to(l, seat, s, to))) {
                return;
            }
        }
        match next {
            Some(to) => {
                let upright = !side;
                if self.seats[seat].aim.is_none_or(|a| a.0 != upright) {
                    let r = self.spot_rect(l, s).unwrap_or_default();
                    self.seats[seat].aim = Some((upright, focus::middle(r, dir)));
                }
                self.go_to(l, seat, to);
            }
            None if !repeated => self.sound(seat, |s| &s.refused),
            None => {}
        }
    }

    /// Left and right belong to this control's value, also at its end.
    fn keeps_sideways(&self, l: usize, i: usize) -> bool {
        let it = &self.layers[l].tree.items[i];
        !it.off
            && match &it.node.kind {
                Kind::Choice { names, .. } => names.len() > 1,
                Kind::Carousel { stops, .. } => stops.len() > 1,
                Kind::Slider { from, to, .. } => from != to,
                _ => false,
            }
    }

    /// Left and right on a control: its new value, or `None` at its end.
    fn turned(&self, l: usize, i: usize, by: i32, wrap: bool) -> Option<What> {
        let it = &self.layers[l].tree.items[i];
        if it.off {
            return None;
        }
        let around = |at: usize, n: usize| {
            let to = at as i32 + by;
            if (0..n as i32).contains(&to) {
                Some(to as usize)
            } else if wrap && n > 1 {
                Some(to.rem_euclid(n as i32) as usize)
            } else {
                None
            }
        };
        match &it.node.kind {
            Kind::Choice { names, at, .. } => around(*at, names.len()).map(What::Choose),
            Kind::Carousel { stops, at } => around(*at, stops.len()).filter(|n| n.abs_diff(*at) == 1).map(What::Choose),
            Kind::Slider { v, from, to, step, .. } => {
                let next = slid(v + by as f32 * parts::stride(*v, *from, *to, *step), *from, *to, *step);
                (next != *v).then_some(What::Slide(next))
            }
            _ => None,
        }
    }

    fn window_view(&self, l: usize, i: usize) -> Rect {
        let seen = self.seen_in(l, i);
        let it = &self.layers[l].tree.items[i];
        if let Kind::Rows(_) = it.node.kind {
            let (x, y) = self.shift(l, i);
            return seen.cut(&it.view.shift(x, y));
        }
        seen
    }

    /// No window around this one is on its way.
    fn resting(&self, l: usize, i: usize) -> bool {
        let layer = &self.layers[l];
        let mut w = i;
        while w != NONE {
            if let Some(s) = layer.memory.scrolls.get(&layer.tree.items[w].node.id)
                && s.at != s.to
            {
                return false;
            }
            w = layer.tree.items[w].window;
        }
        true
    }

    // ---- pressing ----

    /// The root of a row, or the item itself: what holds and what is off.
    fn feel(&mut self, l: usize, s: Spot) -> (f32, bool) {
        let layer = &mut self.layers[l];
        let Some(i) = layer.tree.find(s.id) else { return (0.0, true) };
        if let Kind::Rows(r) = &layer.tree.items[i].node.kind {
            if s.index >= r.count {
                return (0.0, true);
            }
            let make = r.row.clone();
            if let Some(t) = layer.tree.items[i].rows.get(&s.index) {
                return (t.items[0].node.hold, t.items[0].node.off);
            }
            let n = make(s.index);
            return (n.hold, n.off);
        }
        let it = &layer.tree.items[i];
        (it.node.hold, it.off)
    }

    fn fire(&mut self, l: usize, seat: usize, s: Spot, part: Part) {
        let (_, off) = self.feel(l, s);
        if off {
            return self.sound(seat, |s| &s.refused);
        }
        let Some(i) = self.layers[l].tree.find(s.id) else { return };
        let it = &self.layers[l].tree.items[i];
        if let Some(p) = it.node.picks {
            self.sound(seat, |s| &s.change);
            let page = self.layers[l].id;
            return self.events.push(Event { seat, page, id: p.id, index: 0, what: What::Choose(p.n) });
        }
        let what = match (&it.node.kind, part) {
            (Kind::Switch(on), _) => What::Switch(!on),
            (Kind::Choice { .. }, Part::Option(n)) => What::Choose(n),
            (Kind::Choice { .. }, Part::Whole) if it.node.opens => What::Press,
            (Kind::Choice { names, at, .. }, _) => {
                let n = names.len().max(1);
                What::Choose(if part == Part::Less { (at + n - 1) % n } else { (at + 1) % n })
            }
            (Kind::Carousel { .. }, Part::Less) => match self.turned(l, i, -1, false) {
                Some(w) => w,
                None => return,
            },
            (Kind::Carousel { .. }, Part::More) => match self.turned(l, i, 1, false) {
                Some(w) => w,
                None => return,
            },
            (Kind::Slider { unit, .. }, Part::Number) if !unit.is_empty() => return self.begin(l, seat, s.id, false, false),
            (Kind::Slider { .. } | Kind::Plot(_) | Kind::Chart(_), _) => return,
            (Kind::Field { .. }, _) => return self.begin(l, seat, s.id, part == Part::Board && self.has_sign(seat), true),
            _ => What::Press,
        };
        let change = !matches!(what, What::Press);
        self.sound(seat, |s| if change { &s.change } else { &s.press });
        self.event(l, seat, s, what);
    }

    /// Something on the page that this action presses.
    fn key(&mut self, l: usize, seat: usize, a: Action) -> bool {
        let t = &self.layers[l].tree;
        let Some(i) = (0..t.items.len()).find(|i| t.items[*i].node.key == Some(a) && self.allowed(l, *i, seat)) else {
            return false;
        };
        let s = Spot { id: t.items[i].node.id, index: 0 };
        let hold = self.holds(seat, t.items[i].node.hold);
        if hold > 0.0 {
            self.start_press(l, seat, s, Part::Whole, hold, true);
        } else {
            self.fire(l, seat, s, Part::Whole);
        }
        true
    }

    /// So long somebody has to hold it. On a controller the same button does something else a moment
    /// before; whoever clicks, taps or presses a key means it.
    fn holds(&self, seat: usize, hold: f32) -> f32 {
        if self.seats[seat].mode == Mode::Pad { hold } else { 0.0 }
    }

    fn start_press(&mut self, l: usize, seat: usize, spot: Spot, part: Part, hold: f32, keys: bool) {
        let finger = self.seats[seat].finger;
        let page = self.layers[l].id;
        self.seats[seat].press = Some(Press { page, spot, part, since: self.now, keys, finger, hold, done: false, drag: Drag::None });
        self.stir();
    }

    fn end_press(&mut self, seat: usize) {
        let Some(p) = self.seats[seat].press.take() else { return };
        if p.drag == Drag::Plot
            && let Some(l) = self.layers.iter().position(|l| l.id == p.page)
        {
            self.point(l, seat, p.spot, Grip::Cancel);
        }
        self.stir();
    }

    // ---- pictures to point at ----

    /// Where the picture of a plot is, or the field of a chart.
    fn field(&mut self, l: usize, i: usize) -> Rect {
        let it = &self.layers[l].tree.items[i];
        match &it.node.kind {
            Kind::Chart(c) => parts::chart(c, it.inner(), &self.m, &mut self.fonts).area,
            _ => parts::plot(it),
        }
    }

    fn chart(&self, l: usize, i: usize) -> Option<&Rc<Chart>> {
        if let Kind::Chart(c) = &self.layers[l].tree.items[i].node.kind { Some(c).filter(|c| c.reads) } else { None }
    }

    /// The pointer of a person, on the picture of a plot.
    fn point(&mut self, l: usize, seat: usize, s: Spot, grip: Grip) {
        let Some(i) = self.layers[l].tree.find(s.id) else { return };
        let ((dx, dy), (x, y)) = (self.shift(l, i), self.seats[seat].pointer);
        let r = self.field(l, i).shift(dx, dy);
        let part = |v: f32, from: f32, size: f32| ((v - from) / size.max(1.0)).clamp(0.0, 1.0);
        let at = (part(x, r.x, r.w), part(y, r.y, r.h));
        self.event(l, seat, s, What::Point { at, grip });
    }

    /// Where somebody with a controller or keys is on a plot.
    fn cross(&mut self, seat: usize) -> Option<(usize, usize, Cross)> {
        let c = self.seats[seat].cross?;
        let l = self.layer_of(seat).filter(|l| self.layers[*l].id == c.page);
        let i = l.and_then(|l| self.layers[l].tree.find(c.id).filter(|i| self.allowed(l, *i, seat)));
        if i.is_none() {
            self.seats[seat].cross = None;
        }
        Some((l?, i?, c))
    }

    fn cross_says(&mut self, seat: usize, grip: Grip) {
        let Some((l, _, c)) = self.cross(seat) else { return };
        if let Some(c) = &mut self.seats[seat].cross {
            c.down = matches!(grip, Grip::Down | Grip::Move);
        }
        self.event(l, seat, Spot { id: c.id, index: 0 }, What::Point { at: c.at, grip });
        self.stir();
    }

    /// `far`: as a part of the picture's height.
    fn move_cross(&mut self, seat: usize, by: (f32, f32), far: f32) {
        let Some((l, i, c)) = self.cross(seat) else { return };
        let r = self.field(l, i);
        let at = match self.chart(l, i) {
            // from one number to the next, or all along it in about two seconds
            Some(chart) if far == CROSS_STEP => (chart.next(c.at.0, by.0 > 0.0).unwrap_or(c.at.0), c.at.1),
            Some(_) => ((c.at.0 + by.0 * far).clamp(0.0, 1.0), c.at.1),
            None => ((c.at.0 + by.0 * far * r.h / r.w.max(1.0)).clamp(0.0, 1.0), (c.at.1 + by.1 * far).clamp(0.0, 1.0)),
        };
        if at != c.at {
            self.seats[seat].cross = Some(Cross { at, ..c });
            self.cross_says(seat, if c.down { Grip::Move } else { Grip::Over });
        }
    }

    /// Off the picture again; what was held stays as it was before.
    fn leave_cross(&mut self, seat: usize) {
        if self.seats[seat].cross.is_some_and(|c| c.down) {
            return self.cross_says(seat, Grip::Cancel);
        }
        if self.seats[seat].cross.take().is_some() {
            self.stir();
        }
    }

    /// Pictures that are drawn on, for fingers (`Touch::sheets`).
    pub fn sheets(&self) -> Vec<Rect> {
        let Some(l) = self.layers.len().checked_sub(1) else { return Vec::new() };
        let plot = |i: &Item| match &i.node.kind {
            Kind::Plot(_) => Some(parts::plot(i)),
            Kind::Chart(c) if c.reads => Some(i.inner()),
            _ => None,
        };
        let plots = self.layers[l].tree.items.iter().enumerate().filter(|(_, i)| !i.off && !i.gone);
        plots.filter_map(|(i, it)| Some((i, plot(it)?))).map(|(i, r)| {
            let (dx, dy) = self.shift(l, i);
            self.lifted_up(r.shift(dx, dy).cut(&self.seen_in(l, i)))
        }).collect()
    }

    /// Somebody without a pointer reads a chart, from the moment that is shown.
    fn read(&mut self, l: usize, seat: usize, s: Spot) {
        let at = self.layers[l].tree.find(s.id).and_then(|i| self.chart(l, i)?.at).unwrap_or(1.0);
        self.seats[seat].cross = Some(Cross { page: self.layers[l].id, id: s.id, at: (at, 0.5), down: false });
        self.cross_says(seat, Grip::Over);
    }

    fn confirm(&mut self, seat: usize) {
        let Some(l) = self.layer_of(seat) else { return };
        if !self.seats[seat].shown {
            self.seats[seat].shown = true;
            return self.stir();
        }
        let Some(s) = self.layers[l].memory.here[seat] else { return };
        let (hold, off) = self.feel(l, s);
        let hold = self.holds(seat, hold);
        let i = self.layers[l].tree.find(s.id);
        let chart = i.is_some_and(|i| self.chart(l, i).is_some());
        let plot = i.is_some_and(|i| matches!(self.layers[l].tree.items[i].node.kind, Kind::Plot(_)));
        if chart && !off {
            // (left and right alone read a chart; whoever reads it chooses that moment)
            if self.cross(seat).is_some_and(|(_, _, c)| c.id == s.id) {
                return self.cross_says(seat, Grip::Down);
            }
            return self.read(l, seat, s);
        }
        if plot && !off {
            if self.cross(seat).is_some() {
                return self.cross_says(seat, Grip::Down);
            }
            self.sound(seat, |s| &s.press);
            self.seats[seat].cross = Some(Cross { page: self.layers[l].id, id: s.id, at: (0.5, 0.5), down: false });
            return self.cross_says(seat, Grip::Over);
        }
        // (on a slider there is nothing to press but its number)
        let slider = self.layers[l].tree.find(s.id).is_some_and(|i| matches!(self.layers[l].tree.items[i].node.kind, Kind::Slider { .. }));
        let part = if slider { Part::Number } else { Part::Whole };
        self.start_press(l, seat, s, part, hold, true);
        if hold <= 0.0 || off {
            self.fire(l, seat, s, part);
        }
    }

    // ---- pointers ----

    /// What is under a pointer: what can be focused, and which part of it.
    fn hit(&self, l: usize, seat: usize, x: f32, y: f32) -> Option<(Spot, Part)> {
        let layer = &self.layers[l];
        let t = &layer.tree;
        let mut near: Option<(f32, usize)> = None;
        for i in (0..t.items.len()).rev() {
            if !self.allowed(l, i, seat) || !self.seen_in(l, i).contains(x, y) {
                continue;
            }
            let r = self.target(l, i);
            if r.contains(x, y) {
                near = Some((0.0, i));
                break;
            }
            // fingers may miss by a little
            if self.seats[seat].finger {
                let d = (r.x - x).max(x - r.right()).max(0.0).hypot((r.y - y).max(y - r.bottom()).max(0.0));
                if d < self.m.finger * 0.3 && near.is_none_or(|n| d < n.0) {
                    near = Some((d, i));
                }
            }
        }
        // on a scene the house belongs to its board
        let house = || (0..t.items.len()).rev().find(|i| scene::inside(&t.items[*i].area, (x, y)) && self.allowed(l, *i, seat));
        if near.is_none_or(|n| n.0 > 0.0)
            && let Some(i) = self.meant(l, seat, x, y).or_else(|| near.is_none().then(house)?)
        {
            return Some((Spot { id: t.items[i].node.id, index: 0 }, Part::Whole));
        }
        let (_, i) = near?;
        let it = &t.items[i];
        let id = it.node.id;
        let (dx, dy) = self.shift(l, i);
        if let Kind::Rows(r) = &it.node.kind {
            let view = it.view.shift(dx, dy);
            if !view.contains(x, y) {
                return None;
            }
            let at = layer.memory.scrolls.get(&id).map_or(0.0, |s| s.at.1.round());
            let col = (((x - view.x) / it.step.0) as usize).min(it.cols - 1);
            let index = ((y - view.y + at) / it.step.1) as usize * it.cols + col;
            let spot = Spot { id, index };
            return (index < r.count && self.spot_rect(l, spot)?.contains(x, y)).then_some((spot, Part::Whole));
        }
        Some((Spot { id, index: 0 }, parts::under(it, &self.th, &self.m, x - dx, y - dy)))
    }

    /// What the thing under a pointer belongs to (`Node::means`).
    fn meant(&self, l: usize, seat: usize, x: f32, y: f32) -> Option<usize> {
        let t = &self.layers[l].tree;
        let here = |i: &usize| {
            let (it, (dx, dy)) = (&t.items[*i], self.shift(l, *i));
            !it.node.means.is_none() && !it.gone && it.rect.shift(dx, dy).contains(x, y) && self.seen_in(l, *i).contains(x, y)
        };
        let i = t.find(t.items[(0..t.items.len()).rev().find(here)?].node.means)?;
        self.allowed(l, i, seat).then_some(i)
    }

    /// The innermost window here that can be moved.
    fn window_at(&self, l: usize, x: f32, y: f32) -> Option<usize> {
        let t = &self.layers[l].tree;
        (0..t.items.len()).rev().find(|i| {
            let it = &t.items[*i];
            let (dx, dy) = self.shift(l, *i);
            let more = it.size.1 > it.view.h + 0.5 || (it.size.0 > it.view.w + 0.5 && matches!(it.node.kind, Kind::Places(_)));
            it.is_window() && more && it.rect.shift(dx, dy).contains(x, y) && self.seen_in(l, *i).contains(x, y)
        })
    }

    fn pointed(&mut self, seat: usize, x: f32, y: f32) {
        let before = self.seats[seat].pointer;
        self.seats[seat].pointer = (x, y);
        self.seats[seat].steps = false;
        if !std::mem::replace(&mut self.seats[seat].points, true) {
            self.stir();
        }
        if self.pointers || self.pad_pointers {
            self.fresh = true;
        }
        self.leave_cross(seat);
        self.leave_cross(seat);
        let Some(l) = self.layer_of(seat) else { return };
        if let Some(p) = self.seats[seat].press
            && p.drag != Drag::None
        {
            return self.dragged(l, seat, p, (x - before.0, y - before.1));
        }
        if self.seats[seat].finger {
            // the thing under the finger answers at once
            for s in self.window_at(l, x, y).into_iter().collect::<Vec<_>>() {
                let id = self.layers[l].tree.items[s].node.id;
                if let Some(s) = self.layers[l].memory.scrolls.get_mut(&id) {
                    (s.speed, s.to) = ((0.0, 0.0), s.at);
                }
            }
            if self.seats[seat].press.is_none()
                && let Some((s, part)) = self.hit(l, seat, x, y)
            {
                self.start_press(l, seat, s, part, 0.0, false);
            }
            return;
        }
        self.hover(l, seat);
    }

    fn hover(&mut self, l: usize, seat: usize) {
        let (x, y) = self.seats[seat].pointer;
        let hit = self.hit(l, seat, x, y);
        let shown = hit.is_some() && !self.seats[seat].touches;
        let over = hit.map(|h| h.1);
        // (the numbers of a chart are said only while somebody points at it)
        if self.seats[seat].over == Some(Part::Plot)
            && let Some(s) = self.layers[l].memory.here[seat].filter(|s| hit.map(|h| h.0) != Some(*s))
            && self.layers[l].tree.find(s.id).is_some_and(|i| self.chart(l, i).is_some())
        {
            self.point(l, seat, s, Grip::Cancel);
        }
        if std::mem::replace(&mut self.seats[seat].over, over) != over {
            self.stir();
        }
        if self.seats[seat].shown != shown {
            self.seats[seat].shown = shown;
            self.stir();
        }
        if let Some((s, _)) = hit
            && self.layers[l].memory.here[seat] != Some(s)
        {
            self.seats[seat].aim = None;
            self.set_here(l, seat, s);
            self.sound(seat, |s| &s.focus);
            self.stir();
        }
        if let Some((s, Part::Plot)) = hit {
            self.point(l, seat, s, Grip::Over);
        }
    }

    fn dragged(&mut self, l: usize, seat: usize, p: Press, by: (f32, f32)) {
        let (x, y) = self.seats[seat].pointer;
        match p.drag {
            Drag::Slider => self.slide(l, seat, p.spot, x),
            Drag::Plot if self.layers[l].id == p.page => self.point(l, seat, p.spot, Grip::Move),
            Drag::Plot => self.end_press(seat),
            Drag::Text => {
                if let (Some(to), Some(e)) = (self.letter_at(l, seat, p.spot.id), &mut self.seats[seat].edit) {
                    e.caret = to;
                    self.stir();
                }
            }
            Drag::Pan(w) | Drag::Bar(w, _) | Drag::Letters(w) => {
                if w >= self.layers[l].tree.items.len() || self.layers[l].id != p.page {
                    return self.end_press(seat);
                }
                let (dx, dy) = self.shift(l, w);
                let layer = &mut self.layers[l];
                let it = &layer.tree.items[w];
                let s = layer.memory.scrolls.entry(it.node.id).or_default();
                match p.drag {
                    Drag::Pan(_) => s.drag(-by.0, -by.1),
                    Drag::Bar(_, grab) => {
                        if let Some((rail, grip)) = parts::bar(it, 0.0, &self.m) {
                            let part = (y - dy - grab - rail.y) / (rail.h - grip.h).max(1.0);
                            s.at.1 = part.clamp(0.0, 1.0) * (it.size.1 - it.view.h);
                            s.to = s.at;
                        }
                    }
                    _ => {
                        let strip = parts::strip(it, &self.m).shift(dx, dy);
                        if let Kind::Rows(r) = &it.node.kind
                            && !r.letters.is_empty()
                        {
                            let n = ((y - strip.y) / strip.h * r.letters.len() as f32).max(0.0) as usize;
                            let row = r.letters[n.min(r.letters.len() - 1)].1 / it.cols.max(1);
                            s.to.1 = row as f32 * it.step.1;
                        }
                    }
                }
                s.limit(it.view, it.size);
                self.stir();
            }
            Drag::None => {}
        }
    }

    fn slide(&mut self, l: usize, seat: usize, spot: Spot, x: f32) {
        let Some(i) = self.layers[l].tree.find(spot.id) else { return };
        let (dx, _) = self.shift(l, i);
        let it = &self.layers[l].tree.items[i];
        if let Kind::Slider { v, from, to, step, .. } = it.node.kind {
            let t = parts::track(it, &self.m);
            let new = slid(parts::value_at((x - dx - t.x) / t.w, from, to), from, to, step);
            if new != v && !it.off {
                // one event per value, also if the page is slow to follow
                if let Kind::Slider { v, .. } = &mut self.layers[l].tree.items[i].node.kind {
                    *v = new;
                }
                self.event(l, seat, spot, What::Slide(new));
                self.stir();
            }
        }
    }

    fn click(&mut self, seat: usize, down: bool) {
        let Some(l) = self.layer_of(seat) else { return };
        let (x, y) = self.seats[seat].pointer;
        if !down {
            let Some(p) = self.seats[seat].press.filter(|p| !p.keys) else { return };
            if p.drag == Drag::Plot && self.layers[l].id == p.page {
                self.seats[seat].press = None;
                self.point(l, seat, p.spot, Grip::Up);
                return self.stir();
            }
            self.end_press(seat);
            let same = self.layers[l].id == p.page && self.hit(l, seat, x, y).is_some_and(|h| h.0 == p.spot);
            if p.drag == Drag::None && same {
                self.fire(l, seat, p.spot, p.part);
            }
            return;
        }
        // clicking elsewhere ends typing
        let hit = self.hit(l, seat, x, y);
        if let Some(e) = &self.seats[seat].edit
            && !e.board
            && hit.is_none_or(|h| h.0.id != e.id)
        {
            self.finish_typing(Some(seat));
        }
        if let Some((s, part)) = hit {
            self.layers[l].touched = true;
            if self.layers[l].memory.here[seat] != Some(s) {
                self.set_here(l, seat, s);
            }
            let (_, off) = self.feel(l, s);
            self.start_press(l, seat, s, part, 0.0, false);
            if part == Part::Track && !off {
                self.finish_typing(Some(seat));
                if let Some(p) = &mut self.seats[seat].press {
                    p.drag = Drag::Slider;
                }
                self.slide(l, seat, s, x);
            }
            let twice = self.seats[seat].pressed.replace((s.id, self.now)).is_some_and(|(id, when)| id == s.id && self.now - when < TWICE);
            let written = part == Part::Whole || part == Part::Board && !self.has_sign(seat);
            if written && !off && !self.seats[seat].finger && let Some(to) = self.letter_at(l, seat, s.id) {
                if let Some(e) = &mut self.seats[seat].edit {
                    e.go(to);
                    if twice {
                        (e.from, e.caret) = (0, e.text.len());
                    }
                }
                if let Some(p) = self.seats[seat].press.as_mut().filter(|_| !twice) {
                    p.drag = Drag::Text;
                }
                self.stir();
            }
            if part == Part::Plot && !off {
                if let Some(p) = &mut self.seats[seat].press {
                    p.drag = Drag::Plot;
                }
                self.point(l, seat, s, Grip::Down);
            }
            return;
        }
        let layer = &self.layers[l];
        if layer.sheet.is_some() && !layer.at.contains(x, y) && !self.seats[seat].edit.as_ref().is_some_and(|e| e.board) {
            if matches!(&layer.source, Source::Page(p) if p.stays) {
                return;
            }
            return self.event(l, seat, Spot::default(), What::Back);
        }
        if let Some(w) = self.window_at(l, x, y) {
            let (dx, dy) = self.shift(l, w);
            let layer = &self.layers[l];
            let it = &layer.tree.items[w];
            let at = layer.memory.scrolls.get(&it.node.id).map_or(0.0, |s| s.at.1);
            let lettered = matches!(&it.node.kind, Kind::Rows(r) if r.letters.len() > 1);
            let drag = match parts::bar(it, at, &self.m) {
                _ if lettered && parts::strip(it, &self.m).shift(dx, dy).contains(x, y) => Drag::Letters(w),
                Some((rail, grip)) if rail.grow(self.m.px(8.0)).shift(dx, dy).contains(x, y) => {
                    let inside = y - dy - grip.y;
                    Drag::Bar(w, if (0.0..grip.h).contains(&inside) { inside } else { grip.h / 2.0 })
                }
                _ if matches!(it.node.kind, Kind::Places(_)) => Drag::Pan(w),
                _ => Drag::None,
            };
            if drag != Drag::None {
                self.start_press(l, seat, Spot::default(), Part::Whole, 0.0, false);
                if let Some(p) = &mut self.seats[seat].press {
                    p.drag = drag;
                    let p = *p;
                    self.dragged(l, seat, p, (0.0, 0.0));
                }
            }
        }
    }

    /// Wheel, touchpad or finger.
    fn rolled(&mut self, seat: usize, steps: f32) {
        let Some(l) = self.layer_of(seat) else { return };
        let (x, y) = self.seats[seat].pointer;
        let finger = self.seats[seat].finger;
        if let Some((s, Part::Plot)) = self.hit(l, seat, x, y)
            && self.is_lines(l, s.id)
        {
            return self.event(l, seat, s, What::Roll(steps));
        }
        let w = self.window_at(l, x, y).or_else(|| if finger { None } else { self.window_of(l, seat) });
        if finger {
            self.end_press(seat);
        }
        if !finger && self.seats[seat].edit.as_ref().is_some_and(|e| e.number.is_some()) {
            return self.nudge(seat, if steps < 0.0 { 1.0 } else { -1.0 });
        }
        let Some(w) = w else { return };
        // `wusel_input::touch` counts a finger's way in these steps
        let px = steps * if finger { (self.screen.h / 45.0).max(12.0) * 1.5 } else { 110.0 * self.m.k };
        let now = self.now;
        let layer = &mut self.layers[l];
        let it = &layer.tree.items[w];
        let s = layer.memory.scrolls.entry(it.node.id).or_default();
        if finger {
            s.drag(0.0, px);
            let f = &mut self.seats[seat].flick;
            let dt = (now - f.0) as f32;
            let v = if dt > 0.0 && dt < 0.2 && f.2 == w { px / dt } else { 0.0 };
            // several moves may come in one frame
            *f = if dt <= 0.0 { (now, f.1 + px / 0.016, w) } else { (now, f.1 * 0.3 + v * 0.7, w) };
        } else {
            s.push(0.0, px);
        }
        s.limit(it.view, it.size);
        self.stir();
    }

    fn is_lines(&self, l: usize, id: Id) -> bool {
        let t = &self.layers[l].tree;
        t.find(id).is_some_and(|i| matches!(&t.items[i].node.kind, Kind::Plot(p) if p.lines.is_some()))
    }

    /// The page of lines with this name, wherever it is open: its place and how many lines it has.
    fn lines_at(&self, id: Id) -> Option<(Rect, usize)> {
        self.layers.iter().rev().find_map(|l| {
            let it = &l.tree.items[l.tree.find(id)?];
            let Kind::Plot(p) = &it.node.kind else { return None };
            Some((parts::plot(it), p.lines.as_ref()?.all))
        })
    }

    /// What such a page showed last.
    pub fn lines_of(&self, id: impl Into<Id>) -> Option<Rc<Lines>> {
        let id = id.into();
        self.layers.iter().rev().find_map(|l| match &l.tree.items[l.tree.find(id)?].node.kind {
            Kind::Plot(p) => p.lines.clone(),
            _ => None,
        })
    }

    /// How many lines and cells are seen of a page of lines.
    pub fn lines_room(&mut self, id: impl Into<Id>) -> Option<(usize, usize)> {
        let (r, all) = self.lines_at(id.into())?;
        Some(parts::Cells::new(&mut self.fonts, &self.th, &self.m).room(r, all, &self.m))
    }

    /// The row and cell of what is seen that `What::Point` means.
    pub fn lines_spot(&mut self, id: impl Into<Id>, at: (f32, f32)) -> Option<(usize, usize)> {
        let (r, all) = self.lines_at(id.into())?;
        Some(parts::Cells::new(&mut self.fonts, &self.th, &self.m).spot(r, all, at))
    }

    /// Where a row and cell of it are on the screen, as for a list that opens there.
    pub fn lines_place(&mut self, id: impl Into<Id>, (row, cell): (usize, usize)) -> Option<Rect> {
        let (r, all) = self.lines_at(id.into())?;
        let g = parts::Cells::new(&mut self.fonts, &self.th, &self.m);
        let x = r.x + (parts::Cells::beside(all) + cell) as f32 * g.w;
        Some(Rect::new(x, r.y + row as f32 * g.h, g.w, g.h))
    }

    fn window_of(&self, l: usize, seat: usize) -> Option<usize> {
        let t = &self.layers[l].tree;
        let mut i = t.find(self.layers[l].memory.here[seat]?.id)?;
        loop {
            if t.items[i].is_window() && t.items[i].size.1 > t.items[i].view.h + 0.5 {
                return Some(i);
            }
            i = t.items[i].window;
            if i == NONE {
                // a page with one long list: that one
                return (0..t.items.len()).find(|i| t.items[*i].is_window() && t.items[*i].size.1 > t.items[*i].view.h + 0.5);
            }
        }
    }

    /// Page up and down, to the first and last.
    fn leap(&mut self, seat: usize, a: Action) {
        let Some(l) = self.layer_of(seat) else { return };
        let Some(s) = self.layers[l].memory.here[seat] else { return };
        let Some(w) = self.window_of(l, seat) else { return };
        let it = &self.layers[l].tree.items[w];
        let forward = matches!(a, Action::PageDown | Action::Last);
        let whole = matches!(a, Action::First | Action::Last);
        if let Kind::Rows(r) = &it.node.kind {
            let now = if s.id == it.node.id { s.index } else { 0 };
            let page = ((it.view.h / it.step.1) as usize).max(1) * it.cols;
            let index = match (whole, forward) {
                (true, false) => 0,
                (true, true) => r.count - 1,
                (_, true) if !r.letters.is_empty() => r.letters.iter().map(|x| x.1).find(|x| *x > now).unwrap_or(r.count - 1),
                (_, false) if !r.letters.is_empty() => r.letters.iter().map(|x| x.1).rfind(|x| *x < now).unwrap_or(0),
                (_, true) => (now + page).min(r.count - 1),
                (_, false) => now.saturating_sub(page),
            };
            let id = it.node.id;
            self.seats[seat].shown = true;
            return self.go_to(l, seat, Spot { id, index });
        }
        let Some(from) = self.spot_rect(l, s) else { return };
        let way = if whole { it.size.1 } else { it.view.h * 0.8 };
        let to = from.shift(0.0, if forward { way } else { -way });
        let t = &self.layers[l].tree;
        let i = t.find(s.id).unwrap_or(0);
        let all = self.candidates(l, seat, i).into_iter().filter(|c| t.is_inside(c.0, w));
        if let Some(i) = focus::nearest(to, all) {
            let to = self.enter(l, i, seat, to);
            self.seats[seat].shown = true;
            self.go_to(l, seat, to);
        }
    }

    // ---- typing ----

    /// Somebody begins to type. `board`: they asked for the keyboard. `marks`: what is there already is marked.
    fn begin(&mut self, l: usize, seat: usize, field: Id, board: bool, marks: bool) {
        if let Some(e) = &mut self.seats[seat].edit {
            if e.id == field {
                if board && !e.board && !e.system {
                    e.board = true;
                    self.show_board(seat);
                }
                return;
            }
            self.finish_typing(Some(seat));
        }
        let Some(i) = self.layers[l].tree.find(field) else { return };
        let it = &self.layers[l].tree.items[i];
        let (text, most, secret, number) = match &it.node.kind {
            Kind::Field { text, most, secret, .. } => (text.clone(), *most, *secret, None),
            Kind::Slider { v, from, to, step, unit } if !it.off => {
                let n = Number { from: from.min(*to), to: to.max(*from), step: *step, fine: it.node.fine, unit: unit.clone(), marked: true, comma: self.fonts.comma };
                (n.write(*v).into(), 12, false, Some(n))
            }
            _ => return,
        };
        let mode = self.seats[seat].mode;
        // (our digits are larger than those above the letters of a phone)
        let system = self.system_keyboard && mode != Mode::Pad && number.is_none();
        let board = !system && (board || self.system_keyboard || matches!(mode, Mode::Pad | Mode::Touch));
        self.turns += 1;
        let chars: Vec<char> = text.chars().collect();
        let shift = chars.is_empty() && number.is_none();
        // (whoever clicks on a name wants another one more often than a longer one; a long text goes on, and one letter does not
        // take its place)
        let short = it.node.least_h < crate::node::MANY_LINES && chars.len() <= NAME;
        let whole = matches!(mode, Mode::Mouse | Mode::Keys) && !board && !system && number.is_none() && short;
        self.seats[seat].edit = Some(Edit {
            page: self.layers[l].id,
            id: field,
            caret: chars.len(),
            from: if whole && marks { 0 } else { chars.len() },
            moved: 0.0,
            before: text.to_string(),
            text: chars,
            most,
            secret,
            board,
            system,
            shift,
            signs: false,
            number,
            turn: self.turns,
        });
        self.set_here(l, seat, Spot { id: field, index: 0 });
        self.seats[seat].shown |= matches!(mode, Mode::Pad | Mode::Keys);
        self.sound(seat, |s| &s.press);
        if system {
            // (then it is this window's part that goes up)
            self.reveal(l, Spot { id: field, index: 0 });
        }
        if board {
            self.show_board(seat);
        }
        self.stir();
    }

    fn show_board(&mut self, seat: usize) {
        let Some(e) = &self.seats[seat].edit else { return };
        let (shift, signs, secret, number) = (e.shift, e.signs, e.secret, e.number.is_some());
        let (language, done) = (self.language.clone(), self.done_word.clone());
        let make = move |room: &Room, _: &Theme| {
            board::view(&board::Look { language: &language, shift, signs, done: &done, seat, secret, number }, room)
        };
        let source = Source::Made(Rc::new(make));
        let id = BOARD.at(seat);
        if self.is_open(id) {
            self.set(id, source);
        } else {
            self.open_sheet(id, source, Some(seat), Place::Bottom);
        }
    }

    /// Whether a field this person types in has a sign for the keyboard on the screen.
    fn has_sign(&self, seat: usize) -> bool {
        self.has_pads || self.seats[seat].mode == Mode::Touch
    }

    /// The letter of the text somebody types that they point at; `None`: they type in another field, or in none.
    fn letter_at(&self, l: usize, seat: usize, field: Id) -> Option<usize> {
        let e = self.seats[seat].edit.as_ref().filter(|e| e.id == field && e.page == self.layers[l].id && e.number.is_none() && !e.board)?;
        let (x, y) = self.seats[seat].pointer;
        let far = |w: &&crate::paint::Written| (w.at.center().1 - y).abs();
        let line = self.layers[l].written.iter().filter(|w| w.id == field).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        Some(line.letter(x).min(e.text.len()))
    }

    /// The text changed under the caret.
    fn typed(&mut self, seat: usize) {
        let Some(e) = &self.seats[seat].edit else { return };
        if e.number.is_some() {
            return self.stir();
        }
        let (page, id, text) = (e.page, e.id, e.text.iter().collect::<String>());
        self.events.push(Event { seat, page, id, index: 0, what: What::Text(text) });
        self.stir();
    }

    fn insert(&mut self, seat: usize, s: &str) {
        let Some(e) = &mut self.seats[seat].edit else { return };
        let is_number = e.number.is_some();
        let fits = |c: &char| if is_number { c.is_ascii_digit() || "-,.".contains(*c) } else { !c.is_control() };
        if let Some(n) = &mut e.number
            && s.chars().any(|c| fits(&c))
            && std::mem::take(&mut n.marked)
        {
            e.text.clear();
            e.go(0);
        }
        let cut = s.chars().any(|c| fits(&c)) && e.cut();
        let before = e.text.len();
        for c in s.chars().filter(fits) {
            if e.most == 0 || e.text.len() < e.most {
                e.text.insert(e.caret, c);
                e.go(e.caret + 1);
            }
        }
        let shifted = std::mem::take(&mut e.shift);
        if e.text.len() == before && !cut {
            return self.sound(seat, |s| &s.refused);
        }
        let system = e.system;
        if e.board && shifted {
            self.show_board(seat);
        }
        if !system {
            self.sound(seat, |s| &s.key);
        }
        self.typed(seat);
    }

    fn press_key(&mut self, seat: usize, k: Do) {
        let Some(e) = &mut self.seats[seat].edit else { return };
        if let Some(n) = &mut e.number {
            match k {
                Do::Shift | Do::Signs => return,
                Do::Delete if n.marked => {
                    e.text.truncate(1);
                    (e.caret, e.from) = (e.text.len(), e.text.len());
                }
                _ => {}
            }
            n.marked &= matches!(k, Do::Type(_) | Do::Done);
        }
        match k {
            Do::Type(c) => return self.insert(seat, &c.to_string()),
            Do::Shift => e.shift = !e.shift,
            Do::Signs => e.signs = !e.signs,
            // (from what is marked to its end)
            Do::Left if e.from != e.caret => e.go(e.from.min(e.caret)),
            Do::Right if e.from != e.caret => e.go(e.from.max(e.caret)),
            Do::Left => e.go(e.caret.saturating_sub(1)),
            Do::Right => e.go((e.caret + 1).min(e.text.len())),
            Do::Delete => {
                let cut = e.cut();
                if cut || e.caret > 0 {
                    if !cut {
                        e.go(e.caret - 1);
                        e.text.remove(e.caret);
                    }
                    if !e.system {
                        self.sound(seat, |s| &s.key);
                    }
                    return self.typed(seat);
                }
            }
            Do::Done => return self.typed_all(seat),
        }
        if matches!(k, Do::Shift | Do::Signs) && self.seats[seat].edit.as_ref().is_some_and(|e| e.board) {
            self.show_board(seat);
        }
        self.sound(seat, |s| &s.key);
        self.stir();
    }

    /// Somebody says that it is finished. A number that is not allowed stays, and they are told
    /// which ones are.
    fn typed_all(&mut self, seat: usize) {
        if self.wrong_number(seat).is_some() {
            return self.sound(seat, |s| &s.refused);
        }
        self.finish_typing(Some(seat));
    }

    /// The numbers that are allowed, if what somebody types is none of them.
    fn wrong_number(&self, seat: usize) -> Option<Rc<str>> {
        let e = self.seats[seat].edit.as_ref()?;
        let n = e.number.as_ref()?;
        n.read(&e.text.iter().collect::<String>()).is_none().then(|| n.range())
    }

    /// One more or less while a number is typed.
    fn nudge(&mut self, seat: usize, by: f32) {
        let Some(e) = &mut self.seats[seat].edit else { return };
        let Some(n) = &mut e.number else { return };
        let typed = e.text.iter().collect::<String>().replace(',', ".").parse::<f32>().unwrap_or(n.from);
        let by = by * if n.fine > 0.0 && n.fine.fract() == 0.0 { n.fine } else { n.step };
        // (not in the slider's steps from its beginning: from here)
        let next = slid((typed + by).clamp(n.from, n.to), n.from, n.to, n.least());
        e.text = n.write(next).chars().collect();
        n.marked = true;
        e.go(e.text.len());
        self.sound(seat, |s| &s.change);
        self.stir();
    }

    /// `None`: everybody.
    fn finish_typing(&mut self, seat: Option<usize>) {
        for s in 0..MAX_SEATS {
            if seat.is_none_or(|x| x == s)
                && let Some(e) = self.seats[s].edit.take()
            {
                self.close(BOARD.at(s));
                let text: String = e.text.iter().collect();
                let what = match &e.number {
                    None => Some(What::Done),
                    // (what is not allowed is as if nothing had been typed)
                    Some(n) => n.read(&text).filter(|_| text != e.before).map(What::Slide),
                };
                self.events.extend(what.map(|what| Event { seat: s, page: e.page, id: e.id, index: 0, what }));
                self.stir();
            }
        }
    }

    fn undo_typing(&mut self, seat: usize) {
        if let Some(e) = self.seats[seat].edit.take() {
            self.close(BOARD.at(seat));
            let mut say = |what| self.events.push(Event { seat, page: e.page, id: e.id, index: 0, what });
            if e.number.is_none() {
                say(What::Text(e.before));
                say(What::Undone);
            }
            self.sound(seat, |s| &s.back);
            self.stir();
        }
    }

    /// What the keyboard of the system says besides letters.
    fn entry(&mut self, seat: usize, what: Entry) {
        match (&mut self.seats[seat].edit, what) {
            (Some(e), Entry::End) => e.go(e.text.len()),
            (_, Entry::Erase) => self.press_key(seat, Do::Delete),
            (_, Entry::Done) => self.finish_typing(Some(seat)),
            (_, Entry::Closed) => {
                if let Some(e) = self.seats[seat].edit.take() {
                    self.close(BOARD.at(seat));
                    self.events.push(Event { seat, page: e.page, id: e.id, index: 0, what: What::Left });
                    self.stir();
                }
            }
            (None, Entry::End) => {}
        }
    }

    /// Somebody begins to type in a field without having pressed it.
    pub fn type_in(&mut self, seat: usize, field: impl Into<Id>) {
        if let Some(l) = self.layer_of(seat) {
            self.ready(l);
            self.begin(l, seat, field.into(), false, false);
        }
    }

    /// The field that somebody types in without our keys on the screen: where the system has a keyboard
    /// there, it is for this one. The pages keep it free themselves.
    pub fn wanted_entry(&self) -> Option<Field> {
        let e = self.seats.iter().find_map(|s| s.edit.as_ref().filter(|e| !e.board && e.number.is_none()))?;
        let code = |l: &Layer| matches!(&l.source, Source::Page(p) if p.codes.contains(&e.id));
        let kind = match e.secret {
            true => entry::Kind::Secret,
            _ if self.layers.iter().any(|l| l.id == e.page && code(l)) => entry::Kind::Code,
            _ => entry::Kind::Words,
        };
        Some(Field { id: e.id.at(e.turn as usize).0, text: e.text.iter().collect(), most: e.most, kind, at: None })
    }

    /// So many pixels at the lower edge of the screen are under the keyboard of the system. The pages
    /// go up as far as it takes to see the field somebody types in, what it is called, and the
    /// button that goes on from there.
    pub fn covered(&mut self, pixels: f32) {
        self.covered = pixels.clamp(0.0, self.m.screen.h);
    }

    /// How far the pages have to be up now.
    fn needed(&self) -> f32 {
        if self.covered <= 0.0 {
            return 0.0;
        }
        let Some(e) = self.seats.iter().find_map(|s| s.edit.as_ref().filter(|e| !e.board)) else { return 0.0 };
        let there = || {
            let l = self.layers.iter().position(|l| l.id == e.page)?;
            Some((l, self.layers[l].tree.find(e.id)?))
        };
        let Some((l, field)) = there() else { return self.lift };
        let layer = &self.layers[l];
        let seen = |i: usize| {
            let (dx, dy) = self.shift(l, i);
            let r = layer.tree.items[i].rect.shift(dx, dy).cut(&self.seen_in(l, i));
            (r.w > 0.0 && r.h > 0.0).then_some(r)
        };
        // (somebody moved it out of sight)
        let Some(at) = seen(field) else { return self.lift };
        let all = || layer.tree.items.iter().enumerate().filter(|(_, i)| !i.gone);
        let label = all()
            .filter(|(_, i)| matches!(&i.node.kind, Kind::Text(t) if !t.text.is_empty()))
            .filter_map(|(i, _)| seen(i))
            .filter(|r| r.bottom() <= at.y + 1.0 && r.bottom() > at.y - 1.5 * self.m.target && r.x < at.right() && r.right() > at.x)
            .max_by(|a, b| a.bottom().total_cmp(&b.bottom()));
        let named = |id: Id| match &layer.source {
            Source::Page(p) => p.parts.iter().any(|p| matches!(&p.body, Body::Items(all) if all.items.iter().any(|i| i.id == id && i.rank == Rank::Main))),
            Source::Made(_) => false,
        };
        let far = |r: &Rect| (r.center().1 - at.center().1).abs();
        // (some looks draw the way back as large as that, but it does not finish anything)
        let button = all()
            .filter(|(_, i)| i.node.id != BACK && (i.node.plate == Some(Plate::Main) || (!i.node.id.is_none() && named(i.node.id))))
            .filter_map(|(i, _)| seen(i))
            .min_by(|a, b| far(a).total_cmp(&far(b)));
        let row = seen(layer.tree.items[field].target);
        // (where there is not enough room for all of that, the button counts more than a title above)
        let all: Vec<[f32; 2]> = [Some(at), row, button, label].into_iter().flatten().map(|r| [r.y, r.bottom()]).collect();
        entry::lift(&all, self.m.gap, self.m.area.y, self.m.screen.h - self.covered)
    }

    /// Nothing moves away under a finger.
    fn is_held(&self) -> bool {
        self.seats.iter().any(|s| s.used && (s.finger || s.press.is_some_and(|p| !p.keys)))
    }

    /// The pages go up or down; `true`: they are not there yet.
    fn go_up(&mut self, dt: f32) -> bool {
        let to = self.needed();
        if self.lift == to || self.is_held() {
            return false;
        }
        let near = self.lift + (to - self.lift) * (1.0 - (-18.0 * dt).exp());
        let new = if self.calm || (to - near).abs() < 1.0 { to } else { near };
        // (a mouse stays where it is)
        for s in self.seats.iter_mut().filter(|s| s.pointer != (0.0, 0.0)) {
            s.pointer.1 += new - self.lift;
        }
        self.lift = new;
        self.fresh = true;
        new != to
    }

    /// From where the page has something to where it is on the screen.
    fn lifted_up(&self, r: Rect) -> Rect {
        r.shift(0.0, -self.lift)
    }

    /// Who types now, and what.
    pub fn typing(&self, seat: usize) -> Option<String> {
        self.seats[seat].edit.as_ref().map(|e| e.text.iter().collect())
    }

    // ---- input ----

    /// What the keys and buttons of a person mean now.
    pub fn contexts(&self, seat: usize) -> Vec<Context> {
        if self.seats[seat].edit.is_some() {
            vec![Context::Text, Context::Menu, Context::Global]
        } else {
            vec![Context::Menu, Context::Global]
        }
    }

    /// For `Input::update`: everybody has the whole window.
    pub fn views(&self) -> Vec<View> {
        (0..MAX_SEATS).map(|s| View { rect: self.m.screen.into(), contexts: self.contexts(s), targets: Vec::new() }).collect()
    }

    /// Read the devices and do what people want. Once per frame.
    pub fn run(&mut self, input: &mut Input, now: f64) -> Vec<Event> {
        for seat in 0..MAX_SEATS {
            let sheets = if self.seats[seat].used { self.sheets() } else { Vec::new() };
            input.player_mut(seat).touch.sheets = sheets.iter().map(|r| [r.x, r.y, r.right(), r.bottom()]).collect();
        }
        let out = input.update(now, &self.views());
        self.now = now;
        self.sense(input);
        for (n, (seat, o)) in out.iter().enumerate() {
            // (what somebody has in the hand comes behind the first thing they do with it)
            let hand = out[n..].iter().find(|(s, h)| s == seat && matches!(h, Out::Hints(_)));
            if let (Out::Act(_), Some((_, h))) = (o, hand) {
                self.take(*seat, h);
            }
            self.take(*seat, o);
        }
        self.tick(now)
    }

    /// What only the state of the devices tells: fingers, how far a stick is
    /// pushed, and which buttons to show.
    pub fn sense(&mut self, input: &Input) {
        for seat in 0..MAX_SEATS {
            let p = input.player(seat);
            let finger = !p.touch.idle();
            let s = &mut self.seats[seat];
            // (one that has come and gone between two pictures, too)
            s.touches = input.by_finger(seat);
            if s.touches && s.mode != Mode::Touch {
                (s.mode, s.shown) = (Mode::Touch, false);
            } else if !s.touches && s.mode == Mode::Touch {
                s.mode = Mode::Mouse;
            }
            s.stick = p.mapper.amount(Context::Menu, Action::ListDown) - p.mapper.amount(Context::Menu, Action::ListUp);
            let push = p.mapper.direction(Context::Menu, [Action::Up, Action::Down, Action::Left, Action::Right]);
            if s.push == (0.0, 0.0) {
                s.pushed = self.now;
            }
            s.push = push;
            if finger && !s.finger {
                (s.mode, s.shown, s.press) = (Mode::Touch, false, None);
                self.stir();
            } else if !finger && s.finger {
                self.lifted(seat);
            }
            self.seats[seat].finger = finger;
            let held = finger && p.touch.is_held();
            if held != self.seats[seat].held {
                self.seats[seat].held = held;
                self.fresh = true;
            }
        }
        // buttons of whoever used a controller or keys last
        let mut who = self.hint_seat;
        if input.hints(self.last) != Hints::None {
            who = self.last;
        } else if input.hints(who) == Hints::None {
            who = (0..MAX_SEATS).find(|s| self.seats[*s].used && input.hints(*s) != Hints::None).unwrap_or(who);
        }
        let mouse = || self.mouse_hints.then(|| HintSet::of_mouse(input, who)).flatten();
        let set = HintSet::of(input, who).or_else(mouse);
        self.pad = matches!(input.hints(who), Hints::Pad(_));
        self.show_hints(who, set);
        let pads = input.devices.pads().next().is_some();
        self.fresh |= std::mem::replace(&mut self.has_pads, pads) != pads;
        if pads {
            self.has_buttons();
        }
    }

    /// This person goes from one thing to the next by stick, cross or keys, and does not point.
    pub fn steps(&self, seat: usize) -> bool {
        self.seats[seat].steps
    }

    /// The buttons shown are those of a controller: the names of keys are of no use now.
    pub fn shows_pad(&self) -> bool {
        self.pad
    }

    /// Button pictures for this person; `None`: none.
    pub fn show_hints(&mut self, seat: usize, set: Option<HintSet>) {
        if set.is_some() {
            self.has_buttons();
        }
        if self.art.hints != set || self.hint_seat != seat {
            (self.art.hints, self.hint_seat) = (set, seat);
            self.stir();
        }
    }

    /// There is a controller, or somebody has used keys: from now on their pictures have a place
    /// on a touch screen as well, also while fingers are used. Nothing may move under a finger.
    fn has_buttons(&mut self) {
        if !std::mem::replace(&mut self.buttons, true) && self.screen.touch {
            self.layers.iter_mut().for_each(|l| l.arranged = false);
            self.settle_all();
            // (the lists are a little shorter now)
            for l in (0..self.layers.len()).filter(|l| self.is_seen(*l)).collect::<Vec<_>>() {
                for spot in self.layers[l].memory.here.into_iter().flatten() {
                    self.reveal(l, spot);
                }
            }
        }
    }

    /// A finger left the screen: a list goes on moving.
    fn lifted(&mut self, seat: usize) {
        let (when, speed, w) = self.seats[seat].flick;
        self.seats[seat].flick = (0.0, 0.0, 0);
        if self.now - when < 0.08
            && speed.abs() > 150.0
            && !self.calm
            && let Some(l) = self.layer_of(seat)
            && let Some(it) = self.layers[l].tree.items.get(w)
        {
            let id = it.node.id;
            if let Some(s) = self.layers[l].memory.scrolls.get_mut(&id) {
                s.speed.1 = speed.clamp(-9000.0, 9000.0);
            }
        }
    }

    /// One thing somebody did.
    pub fn take(&mut self, seat: usize, o: &Out) {
        match o {
            Out::Seat(e) => {
                match e {
                    SeatEvent::Joined(_) => self.join(seat),
                    SeatEvent::Left => self.leave(seat),
                    _ => {}
                }
                self.events.push(Event { seat, page: self.page(), id: Id::NONE, index: 0, what: What::Seat(*e) });
            }
            Out::Hints(h) => {
                let moves = self.pad_pointers;
                let s = &mut self.seats[seat];
                if !moves && !matches!(h, Hints::None) && std::mem::take(&mut s.points) {
                    self.fresh = true;
                }
                match h {
                    Hints::Pad(_) => s.mode = Mode::Pad,
                    Hints::Keys => s.mode = Mode::Keys,
                    Hints::None if s.touches => s.mode = Mode::Touch,
                    Hints::None if !matches!(s.mode, Mode::Touch) || !s.finger => s.mode = Mode::Mouse,
                    Hints::None => {}
                }
            }
            _ if !self.seats[seat].used => {}
            Out::Pointer { x, y, .. } => {
                self.last = seat;
                self.ready_for(seat);
                self.pointed(seat, *x, *y + self.lift);
            }
            Out::Text(t) => self.insert(seat, t),
            Out::Entry(e) => self.entry(seat, *e),
            Out::Act(a) => {
                self.last = seat;
                self.ready_for(seat);
                self.act(seat, a);
            }
            Out::Heard(h) => self.heard.push((seat, *h)),
            // (whoever has a text of many lines on a page takes them before)
            Out::Key { .. } => {}
        }
    }

    fn ready_for(&mut self, seat: usize) {
        if let Some(l) = self.layer_of(seat) {
            self.ready(l);
        }
    }

    fn act(&mut self, seat: usize, a: &Act) {
        use Action as A;
        let down = a.phase == Phase::Down;
        let typing = self.seats[seat].edit.is_some();
        let on_board = self.seats[seat].edit.as_ref().is_some_and(|e| e.board);
        if a.context == Context::Text {
            match (a.action, a.phase) {
                (A::Confirm, Phase::Down) => self.typed_all(seat),
                (A::Cancel, Phase::Down) => self.undo_typing(seat),
                (A::DeleteLetter, Phase::Down | Phase::Repeat) => self.press_key(seat, Do::Delete),
                _ => {}
            }
            return;
        }
        if a.context != Context::Menu {
            if down && a.action != A::Click {
                self.events.push(Event { seat, page: self.page(), id: Id::NONE, index: 0, what: What::Act(a.action) });
            }
            return;
        }
        if typing && !on_board && down && let Some(e) = self.seats[seat].edit.as_mut().filter(|_| matches!(a.action, A::First | A::Last)) {
            e.go(if a.action == A::First { 0 } else { e.text.len() });
            return self.stir();
        }
        let dir = [A::Up, A::Down, A::Left, A::Right].iter().position(|x| *x == a.action).map(|n| DIRS[n]);
        if let Some(d) = dir {
            if typing && !on_board {
                // the arrows move the caret
                return match (d, a.phase) {
                    (Dir::Left, Phase::Down | Phase::Repeat) => self.press_key(seat, Do::Left),
                    (Dir::Right, Phase::Down | Phase::Repeat) => self.press_key(seat, Do::Right),
                    (Dir::Up, Phase::Down | Phase::Repeat) => self.nudge(seat, 1.0),
                    (Dir::Down, Phase::Down | Phase::Repeat) => self.nudge(seat, -1.0),
                    _ => {}
                };
            }
            return match a.phase {
                Phase::Down => self.step(seat, d, false),
                Phase::Repeat => self.step(seat, d, true),
                _ => {}
            };
        }
        let Some(l) = self.layer_of(seat) else { return };
        match (a.action, a.phase) {
            (A::Click, Phase::Down) => self.click(seat, true),
            (A::Click, Phase::Up) => self.click(seat, false),
            (A::ListUp, Phase::Step) => self.rolled(seat, -a.amount),
            (A::ListDown, Phase::Step) => self.rolled(seat, a.amount),
            // `sense` knows better, but this is enough without it
            (A::ListUp | A::ListDown, Phase::Up) => self.seats[seat].stick = 0.0,
            (A::ListUp, _) => self.seats[seat].stick = -a.amount,
            (A::ListDown, _) => self.seats[seat].stick = a.amount,
            (A::RightClick, Phase::Down) => {
                let (x, y) = self.seats[seat].pointer;
                self.end_press(seat);
                if let Some((s, part)) = self.hit(l, seat, x, y) {
                    self.layers[l].touched = true;
                    self.set_here(l, seat, s);
                    self.stir();
                    if part == Part::Plot {
                        self.point(l, seat, s, Grip::Over);
                    }
                    self.event(l, seat, s, What::More);
                }
            }
            (A::Confirm, Phase::Down) if typing && !on_board => self.typed_all(seat),
            (A::Confirm, Phase::Down) => self.confirm(seat),
            (A::Confirm, Phase::Up) if self.seats[seat].cross.is_some_and(|c| c.down) => self.cross_says(seat, Grip::Up),
            // (nothing is held on a chart: that goes back at once)
            (A::Back, Phase::Down) if !typing && self.cross(seat).is_some_and(|(l, i, _)| self.chart(l, i).is_none()) => self.leave_cross(seat),
            (A::Confirm, Phase::Up) | (_, Phase::Up) => {
                if let Some(p) = self.seats[seat].press.filter(|p| p.keys) {
                    self.end_press(seat);
                    if p.hold > 0.0 && !p.done && self.layers[l].id == p.page && !self.feel(l, p.spot).1 {
                        self.event(l, seat, p.spot, What::Short);
                    }
                }
            }
            (A::PreviousTab, Phase::Down) if typing => self.press_key(seat, Do::Left),
            (A::NextTab, Phase::Down) if typing => self.press_key(seat, Do::Right),
            (A::Details, Phase::Down) if typing => self.insert(seat, " "),
            (A::PageUp, Phase::Down) if typing => self.press_key(seat, Do::Shift),
            (A::PageDown, Phase::Down) if typing => self.press_key(seat, Do::Signs),
            _ if typing => {}
            (A::Back, Phase::Down) => {
                if !self.key(l, seat, A::Back) {
                    self.event(l, seat, Spot::default(), What::Back);
                }
            }
            (A::PreviousTab | A::NextTab, Phase::Down) => {
                let by = if a.action == A::NextTab { 1 } else { -1 };
                let t = &self.layers[l].tree;
                let tabs = |i: &usize| matches!(t.items[*i].node.kind, Kind::Choice { tabs: true, .. }) && self.allowed(l, *i, seat);
                if let Some(i) = (0..t.items.len()).find(tabs)
                    && let Some(what) = self.turned(l, i, by, true)
                {
                    let id = t.items[i].node.id;
                    self.sound(seat, |s| &s.change);
                    self.event(l, seat, Spot { id, index: 0 }, what);
                } else {
                    // the same, but the options are things of their own
                    let all = t.items.iter().filter_map(|i| i.node.picks.filter(|p| p.tabs).map(|p| (p, i.node.chosen)));
                    let all: Vec<(Picks, bool)> = all.collect();
                    if let Some(at) = all.iter().position(|a| a.1) {
                        let next = all[(at + if by > 0 { 1 } else { all.len() - 1 }) % all.len()].0;
                        self.sound(seat, |s| &s.change);
                        let page = self.layers[l].id;
                        self.events.push(Event { seat, page, id: next.id, index: 0, what: What::Choose(next.n) });
                    }
                }
            }
            (A::PageUp | A::PageDown | A::First | A::Last, Phase::Down | Phase::Repeat) => self.leap(seat, a.action),
            (A::Details, Phase::Down) => {
                if !self.key(l, seat, A::Details)
                    && let Some(s) = self.layers[l].memory.here[seat]
                {
                    self.event(l, seat, s, What::More);
                }
            }
            (other, Phase::Down) => {
                if !self.key(l, seat, other) {
                    self.event(l, seat, Spot::default(), What::Act(other));
                }
            }
            _ => {}
        }
    }

    // ---- time ----

    /// Time passes: scrolling, holding, pages on their way. Returns what
    /// happened since the last call.
    pub fn tick(&mut self, now: f64) -> Vec<Event> {
        self.now = now;
        self.ready_all();
        for seat in 0..MAX_SEATS {
            if !self.seats[seat].used {
                continue;
            }
            if let Some(p) = self.seats[seat].press
                && p.hold > 0.0
                && !p.done
            {
                if now - p.since >= p.hold as f64 {
                    if let Some(x) = &mut self.seats[seat].press {
                        x.done = true;
                    }
                    if let Some(l) = self.layers.iter().position(|l| l.id == p.page) {
                        self.fire(l, seat, p.spot, p.part);
                    }
                }
                self.stir();
            }
            if self.seats[seat].finger && self.seats[seat].press.is_some_and(|p| !p.finger) {
                self.seats[seat].press = None;
            }
            let push = self.seats[seat].push;
            if self.seats[seat].cross.is_some() && push != (0.0, 0.0) {
                // the first step was made by the press itself
                if now - self.seats[seat].pushed > 0.2 {
                    let dt = (now - self.painted_at).clamp(0.0, 0.05) as f32;
                    self.move_cross(seat, push, CROSS_SPEED * push.0.hypot(push.1).min(1.0) * dt);
                }
                self.stir();
            }
            let stick = self.seats[seat].stick;
            if stick.abs() > 0.05
                && let Some(l) = self.layer_of(seat)
                && let Some(w) = self.window_of(l, seat)
            {
                let dt = (now - self.painted_at).clamp(0.0, 0.05) as f32;
                let layer = &mut self.layers[l];
                let it = &layer.tree.items[w];
                let s = layer.memory.scrolls.entry(it.node.id).or_default();
                s.push(0.0, stick * stick.abs() * 2400.0 * self.m.k * dt);
                s.limit(it.view, it.size);
                self.stir();
            }
        }
        self.board_events();
        for e in self.events.iter().filter(|e| !e.id.is_none()) {
            self.layers.iter_mut().filter(|l| l.id == e.page).for_each(|l| l.used = e.id);
        }
        std::mem::take(&mut self.events)
    }

    fn ready_all(&mut self) {
        for l in 0..self.layers.len() {
            if self.is_seen(l) {
                self.ready(l);
            }
        }
    }

    /// Presses on the keyboard are ours, not the application's.
    fn board_events(&mut self) {
        let mine = |e: &Event| (0..MAX_SEATS).find(|s| e.page == BOARD.at(*s));
        let (keys, rest): (Vec<Event>, Vec<Event>) = std::mem::take(&mut self.events).into_iter().partition(|e| mine(e).is_some());
        self.events = rest;
        for e in keys {
            let Some(seat) = mine(&e) else { continue };
            let Some(x) = &self.seats[seat].edit else { continue };
            let all = board::keys(&self.language, x.shift, x.signs, x.number.is_some());
            let mut found = None;
            for (r, line) in all.iter().enumerate() {
                for (n, k) in line.iter().enumerate() {
                    if board::key_id(seat, r, n) == e.id {
                        found = Some(*k);
                    }
                }
            }
            if let (Some(k), What::Press) = (found, &e.what) {
                // the sound of the press itself is enough
                self.sounds.pop();
                self.press_key(seat, k);
            }
        }
    }

    // ---- painting ----

    /// The picture for this moment.
    pub fn paint(&mut self, now: f64) -> Frame<'_> {
        self.now = now;
        let dt = (now - self.painted_at).clamp(0.0, 0.1) as f32;
        self.painted_at = now;
        self.dt = if self.rested { dt.min(1.0 / 60.0) } else { dt };
        let most = files::kept(&self.screen);
        let stirred = self.art.files.pass(now, most);
        // (one budget for both: the pictures of maps have what the large ones leave of it, a quarter at least)
        let left = most.saturating_sub(self.art.files.bytes()).max(most / 4);
        if stirred | self.art.tidy(now, left) {
            self.stir();
        }
        // (and where a page needs more large ones than that, those the look draws itself wait packed sooner)
        let own = packed::kept(self.screen.touch);
        let own = own.saturating_sub(self.art.files.bytes().saturating_sub(most)).max(own / 4);
        for pic in self.art.packed.tidy(self.art.shown.iter(), now, own) {
            self.art.files.change(files::Change::Remove(pic));
        }
        self.ready_all();
        let mut again = self.go_up(self.dt);
        for l in 0..self.layers.len() {
            if self.is_seen(l) {
                again |= self.pass(l, dt);
            }
        }
        // whoever moved still approaches
        let quick = if self.calm { 0.0 } else { self.th.quick as f64 };
        for s in self.seats.iter().filter(|s| s.used && s.shown) {
            if now - s.since < quick + 0.05 {
                self.layers.iter_mut().for_each(|l| l.painted = false);
                again = true;
                break;
            }
        }
        let mut changed = self.fresh;
        for l in 0..self.layers.len() {
            if self.is_seen(l) && (!self.layers[l].painted || self.layers[l].again) {
                self.paint_layer(l, dt);
                changed = true;
            }
            again |= self.is_seen(l) && self.layers[l].again;
        }
        self.notes.retain(|n| n.until > now);
        let tip = self.tip();
        // what moves by itself does so a few times a second
        let tick = (now * scene::PICTURES).floor() as i64;
        let stirs = self.lively && !self.calm && tick != self.ticked;
        self.ticked = tick;
        let dimmed = scene::dusk(self.hour);
        let stirs = stirs || (dimmed - self.dimmed).abs() > 0.004;
        if (dimmed - self.dimmed).abs() > 0.004 {
            // (the next picture has their colours of the evening)
            self.layers.iter_mut().for_each(|l| l.painted = false);
        }
        self.dimmed = if stirs { dimmed } else { self.dimmed };
        let moving = self.leaving.is_some() || self.layers.iter().any(|l| l.enter.is_some());
        if changed || moving || stirs || self.moves || !self.notes.is_empty() || tip != self.tipped {
            self.moves = false;
            self.compose(tip);
            changed = true;
            if !self.art.files.is_empty() {
                self.art.files.seen(self.out.pictures());
            }
            self.art.shown.clear();
            self.art.shown.extend(self.out.pictures());
            for (pic, large) in self.art.packed.show(self.art.shown.iter(), now) {
                self.art.files.change(files::Change::Set(pic, large));
            }
        }
        again |= moving || self.moves || self.art.files.busy() || !self.notes.is_empty() || self.tip_soon();
        self.fresh = false;
        self.rested = !again;
        let next = match (again, self.lively && !self.calm) {
            (true, _) => 0.0,
            (_, true) => ((tick + 1) as f64 / scene::PICTURES - now).max(0.001),
            _ => f64::INFINITY,
        };
        Frame { list: &self.out, changed, again, next }
    }

    /// Seconds until `paint` has something new to show; 0: now. After `tick`,
    /// for a program that draws only when it has to.
    pub fn due(&self) -> f64 {
        let seen = |l: usize| self.is_seen(l) && (!self.layers[l].painted || self.layers[l].again || self.layers[l].enter.is_some());
        let near = if self.calm { 0.0 } else { f64::from(self.th.quick) } + 0.05;
        let now = self.fresh
            || self.moves
            || ((self.covered > 0.0 || self.lift > 0.0) && !self.is_held() && self.needed() != self.lift)
            || self.leaving.is_some()
            || !self.notes.is_empty()
            || self.art.files.busy()
            || (0..self.layers.len()).any(seen)
            || self.seats.iter().any(|s| s.used && s.shown && self.now - s.since < near)
            || (scene::dusk(self.hour) - self.dimmed).abs() > 0.004
            || self.tip_soon();
        match (now, self.lively && !self.calm) {
            (true, _) => 0.0,
            (_, true) => ((self.ticked + 1) as f64 / scene::PICTURES - self.now).max(0.0),
            _ => f64::INFINITY,
        }
    }

    /// Windows of a page move on.
    fn pass(&mut self, l: usize, dt: f32) -> bool {
        let layer = &mut self.layers[l];
        let mut moves = false;
        for it in layer.tree.items.iter().filter(|i| i.is_window()) {
            if let Some(s) = layer.memory.scrolls.get_mut(&it.node.id) {
                moves |= s.pass(dt, self.calm, it.view, it.size);
            }
        }
        if moves {
            layer.painted = false;
            // the list moves under a mouse that does not
            for seat in 0..MAX_SEATS {
                if self.seats[seat].used && self.seats[seat].mode == Mode::Mouse && self.seats[seat].shown && self.layer_of(seat) == Some(l) {
                    self.hover(l, seat);
                }
            }
        }
        moves
    }

    fn several(&self) -> bool {
        self.seats.iter().filter(|s| s.used).count() > 1
    }

    fn paint_layer(&mut self, l: usize, dt: f32) {
        let quick = if self.calm { 0.0 } else { self.th.quick };
        let now = self.now;
        let mut here = Vec::new();
        let (mut held, mut typed) = (Vec::new(), Vec::new());
        for (n, s) in self.seats.iter().enumerate().filter(|s| s.1.used) {
            if let Some(e) = &s.edit {
                let text: String = e.text.iter().collect();
                let marked = e.number.as_ref().is_some_and(|n| n.marked);
                let one = |id| Typed { seat: n, id, text: text.clone(), caret: e.caret, board: e.board, marked, from: e.from, sign: !e.board && self.has_sign(n), moved: e.moved };
                if e.page == self.layers[l].id {
                    typed.push(one(e.id));
                }
                typed.push(one(board::PREVIEW.at(n)));
            }
            if self.layer_of(n) != Some(l) {
                continue;
            }
            // (who points at a chart sees where: the line at that moment is enough)
            let reads = |x: Spot| !s.steps && self.layers[l].tree.find(x.id).is_some_and(|i| self.chart(l, i).is_some());
            if let (Some(x), true) = (self.layers[l].memory.here[n].filter(|x| !reads(*x)), s.shown) {
                let t = if quick > 0.0 { ((now - s.since) as f32 / quick).clamp(0.05, 1.0) } else { 1.0 };
                let points = s.points.then_some((s.pointer.0, s.pointer.1));
                here.push(Here { seat: n, id: x.id, index: x.index, since: s.since, t, points });
            }
            if let Some(p) = s.press.filter(|p| p.page == self.layers[l].id && !p.done) {
                let part = if p.hold > 0.0 { ((now - p.since) as f32 / p.hold).max(0.001) } else { 0.0 };
                held.push(Held { id: p.spot.id, index: p.spot.index, part });
            }
        }
        let crosses = self.seats.iter().enumerate().filter_map(|(n, s)| {
            let c = s.cross.filter(|c| c.page == self.layers[l].id)?;
            Some((n, c.id, c.at, c.down))
        });
        let crosses = crosses.collect();
        let mut help = self.help_of(l);
        // (the last person may be on a sheet over the page that tells it)
        let on = self.layer_of(self.last).filter(|on| *on >= l && self.told(l).is_some());
        let mut asks = Asks::Nothing;
        if let Some(told) = self.told(l) {
            help = on.map_or_else(|| help.clone(), |on| self.help_of(on));
            // (a sign says its name where there is no strip; that is no help)
            if matches!(&self.layers[l].source, Source::Page(p) if p.back.as_ref() == Some(&help)) {
                help = "".into();
            }
            asks = self.asks(l, told, &help);
            if help.is_empty() {
                help = told.idle.clone();
            }
        }
        let several = self.several();
        let mut tree = std::mem::take(&mut self.layers[l].tree);
        let layer = &mut self.layers[l];
        let look = (&self.th, &self.m);
        let mut p = Painter::new(look, &mut self.fonts, &mut self.art, &layer.memory.scrolls, &mut layer.memory.slides, now);
        p.out = std::mem::take(&mut layer.list);
        (p.here, p.held, p.typed, p.help, p.crosses) = (here, held, typed, help, crosses);
        (p.several, p.hint_seat, p.dt, p.calm, p.asks) = (several, self.hint_seat, dt, self.calm, asks);
        p.typing = (0..MAX_SEATS).any(|s| layer.id == BOARD.at(s));
        p.dusk = scene::dusk(self.hour);
        p.out.clear();
        p.run(&mut tree);
        let (list, again, texts, unexplained, ringed, written) = (p.out, p.again, p.texts, p.unexplained, p.ringed, p.written);
        let layer = &mut self.layers[l];
        for e in self.seats.iter_mut().filter_map(|s| s.edit.as_mut()).filter(|e| e.page == layer.id) {
            if let Some(w) = written.iter().find(|w| w.id == e.id) {
                e.moved = w.moved;
            }
        }
        layer.written = written;
        layer.ringed = ringed;
        layer.unexplained = unexplained || !tree.items.iter().any(|i| matches!(i.node.kind, Kind::Explain { .. }));
        (layer.list, layer.again, layer.texts, layer.tree, layer.painted) = (list, again, texts, tree, true);
        self.work.painted += 1;
    }

    /// How the last person can hear more about what they are at.
    fn asks(&self, l: usize, told: &Told, help: &str) -> Asks {
        let here = self.layer_of(self.last).filter(|on| *on == l).and_then(|_| self.layers[l].memory.here[self.last]);
        if help.is_empty() || !here.is_some_and(|s| told.more.contains(&s.id)) {
            return Asks::Nothing;
        }
        match self.seats[self.last].mode {
            Mode::Mouse => Asks::Mouse,
            Mode::Touch => Asks::Touch,
            Mode::Pad | Mode::Keys => Asks::Buttons,
        }
    }

    /// The help of what the last person is at.
    fn help_of(&self, l: usize) -> Rc<str> {
        let none: Rc<str> = "".into();
        let seat = if self.layer_of(self.last) == Some(l) { self.last } else { return none };
        let who = &self.seats[seat];
        if let Some(allowed) = self.wrong_number(seat) {
            return allowed;
        }
        if who.mode == Mode::Mouse && !who.shown && who.edit.is_none() {
            // the pointer is at nothing: it would be about something that nobody sees
            return none;
        }
        if who.mode == Mode::Touch && !self.layers[l].touched && !who.shown && self.told_below(l).is_some() {
            return none;
        }
        let Some(s) = self.layers[l].memory.here[seat] else { return none };
        let t = &self.layers[l].tree;
        let Some(i) = t.find(s.id) else { return none };
        match &t.items[i].node.kind {
            Kind::Rows(r) if s.index < r.count => match t.items[i].rows.get(&s.index) {
                Some(t) => t.items[0].node.help.clone(),
                None => (r.row)(s.index).help,
            },
            _ => t.items[i].node.help.clone(),
        }
    }

    /// Help that has no line of its own on the page: next to what it is
    /// about.
    fn tip(&self) -> Option<(Rc<str>, Rect)> {
        let l = self.layer_of(self.last)?;
        let s = &self.seats[self.last];
        if !self.layers[l].unexplained || self.told_below(l).is_some() {
            return None;
        }
        if let Some(e) = &s.edit {
            return self.wrong_number(self.last).and_then(|allowed| Some((allowed, self.spot_rect(l, Spot { id: e.id, index: 0 })?)));
        }
        let spot = if s.held {
            s.press.filter(|p| p.page == self.layers[l].id)?.spot
        } else if s.shown && self.now - s.since >= HELP {
            self.layers[l].memory.here[self.last].filter(|h| self.is_pointed_at(l, *h))?
        } else {
            return None;
        };
        let help = self.help_of(l);
        (!help.is_empty()).then_some((help, self.spot_rect(l, spot)?))
    }

    /// It will come although nothing else happens.
    fn tip_soon(&self) -> bool {
        let s = &self.seats[self.last];
        let waits = s.used && s.shown && self.now - s.since < HELP;
        let about = |l: usize| self.layers[l].memory.here[self.last].is_some_and(|h| self.is_pointed_at(l, h));
        waits && self.layer_of(self.last).is_some_and(|l| self.layers[l].unexplained && self.told_below(l).is_none() && about(l) && !self.help_of(l).is_empty())
    }

    /// With the mouse a page that has just opened begins at something, too, but the pointer is
    /// still where it was: help next to that would be about something nobody has asked for.
    fn is_pointed_at(&self, l: usize, spot: Spot) -> bool {
        let s = &self.seats[self.last];
        s.mode != Mode::Mouse || self.hit(l, self.last, s.pointer.0, s.pointer.1).is_some_and(|h| h.0 == spot)
    }

    /// A small thing over everything else.
    fn float(&mut self, node: Node, at: impl FnOnce(f32, f32, Rect) -> Rect, alpha: f32) {
        let mut tree = Tree::new(node);
        let area = self.m.area;
        let mut lay = Lay { t: &mut tree, fonts: &mut self.fonts, th: &self.th, m: &self.m };
        let (w, h) = lay.wanted((area.w * 0.9, area.h * 0.5));
        lay.run(at(w, h, area));
        let (scrolls, mut slides) = (HashMap::new(), HashMap::new());
        let mut p = Painter::new((&self.th, &self.m), &mut self.fonts, &mut self.art, &scrolls, &mut slides, self.now);
        p.run(&mut tree);
        let list = p.out;
        self.floating.append(&mut p.texts);
        self.out.push(State { alpha, ..State::default() });
        self.out.append(&list);
        self.out.pop();
    }

    /// Seconds in which a picture comes that was read from its file.
    fn fade(&self) -> f32 {
        if self.calm { 0.0 } else { 2.0 * self.th.quick }
    }

    /// What is behind a page is not there yet, not even roughly.
    fn is_missing(&mut self, b: &Backdrop) -> bool {
        let names: Vec<String> = match b {
            Backdrop::Picture(name) => vec![name.clone()],
            Backdrop::Scene(s) => {
                let n = s.choose(&self.room()).unwrap_or_else(|| s.nearest(self.m.screen));
                s.layouts[n].files(self.dimmed).into_iter().map(String::from).collect()
            }
            _ => return false,
        };
        names.iter().any(|n| self.art.files.has(id(n)) && self.art.look(id(n), self.now, 0.0).is_none())
    }

    /// A scene, laid over the whole screen, with everything that is lit and
    /// moves on it. `page`: the one that is on it, unless that goes away.
    fn stage(&mut self, s: &Rc<Scene>, alpha: f32, page: Option<usize>) {
        let chosen = s.choose(&self.room());
        let n = chosen.unwrap_or_else(|| s.nearest(self.m.screen));
        let Some(l) = s.layouts.get(n) else { return };
        let (screen, c, evening) = (self.m.screen, l.cover(self.m.screen), self.dimmed);
        let file = self.art.files.size(id(&l.picture));
        let of = |r: Rect| l.part_of(Rect::new((r.x - c.x) / c.k, (r.y - c.y) / c.k, r.w / c.k, r.h / c.k), file);
        let pieces = l.pieces(screen, file);
        let dusk = mixed(WHITE, [l.dusk[0], l.dusk[1], l.dusk[2], 255], evening);
        self.out.push(State { alpha, ..State::default() });
        let fade = self.fade();
        for (i, name) in l.files(evening).into_iter().enumerate() {
            let over = if i == 0 { 1.0 } else { evening };
            let tint = if l.evening.is_empty() { dusk } else { WHITE };
            let Some(seen) = self.art.look(id(name), self.now, fade) else { continue };
            self.moves |= seen.moves();
            for (pic, t) in seen.of {
                let tint = faded(tint, t * over);
                self.out.cmds.extend(pieces.iter().map(|&(at, part)| Cmd::Picture { pic, at, part, radius: 0.0, tint }));
            }
        }
        // (nobody waits for them)
        let lamps = Some(id(&l.lamps)).filter(|_| evening > 0.0 && !l.lamps.is_empty());
        if let Some(seen) = lamps.and_then(|n| self.art.look(n, self.now, fade)) {
            self.moves |= seen.moves();
            for (pic, t) in seen.of {
                let tint = faded(WHITE, t * evening);
                self.out.cmds.extend(pieces.iter().map(|&(at, part)| Cmd::Sprite { pic, at, part, tint, light: true, behind: None }));
            }
        }
        if chosen.is_none() {
            // the usual arrangement lies over it
            let veil = self.th.veil;
            self.out.fill(screen, 0.0, veil);
        } else {
            self.lit(s, l, c, page);
            let t = if self.calm { 10.0 } else { (self.now * scene::PICTURES).floor() / scene::PICTURES };
            let mut all: Vec<(Drawn, Color)> = l.moving(t).into_iter().map(|d| if d.light { (d, WHITE) } else { (d, dusk) }).collect();
            self.lively |= !l.moving.is_empty();
            if let Some(p) = page {
                self.walkers(p, Some((s, n, c)), &mut all);
            }
            all.sort_by(|a, b| a.0.near.total_cmp(&b.0.near));
            let near = Some(id(&l.near)).filter(|_| !l.near.is_empty());
            for (d, tint) in all {
                let at = c.rect(d.at);
                let behind = near.filter(|_| d.near < 255.0).map(|pic| Behind { pic, part: of(at), near: d.near });
                self.sprite(&d, at, tint, behind);
            }
        }
        self.out.pop();
    }

    fn sprite(&mut self, d: &Drawn, at: Rect, tint: Color, behind: Option<Behind>) {
        if let Some(b) = behind {
            // (without it nothing would hide what is behind)
            self.art.look(b.pic, self.now, 0.0);
        }
        let Some(seen) = self.art.look(d.picture, self.now, 0.0) else { return };
        for (pic, t) in seen.of {
            self.out.cmds.push(Cmd::Sprite { pic, at, part: d.part, tint: faded(tint, t * d.alpha), light: d.light, behind });
        }
    }

    /// The places somebody is at or presses, on their way to be lit or back.
    fn lit(&mut self, s: &Scene, l: &scene::Layout, c: Cover, page: Option<usize>) {
        for p in l.places.iter().filter(|p| p.lit.is_some() || p.pressed.is_some() || p.locked.is_some()) {
            let name = id(&p.name);
            let (mut here, mut down, mut off) = (false, false, false);
            if let Some(x) = page.map(|p| &self.layers[p]) {
                off = x.tree.find(name).is_some_and(|i| x.tree.items[i].off);
                for (seat, who) in self.seats.iter().enumerate().filter(|s| s.1.used) {
                    here |= who.shown && x.memory.here[seat].is_some_and(|h| h.id == name) && x.owner.is_none_or(|o| o == seat);
                    down |= who.press.is_some_and(|p| p.page == x.id && p.spot.id == name && !p.done);
                }
            }
            let now = self.lights.entry((id(&s.name), name)).or_default();
            let step = |v: f32, on: bool, (up, back): (f32, f32)| {
                let (to, seconds) = if on { (1.0, up) } else { (0.0f32, back) };
                let by = if self.calm || seconds <= 0.0 { 1.0 } else { self.dt / seconds };
                if to > v { (v + by).min(to) } else { (v - by).max(to) }
            };
            *now = (step(now.0, here, l.fade), step(now.1, down, (0.05, 0.12)));
            let (light, press) = *now;
            self.moves |= (light != f32::from(here)) || (press != f32::from(down));
            for (x, t) in [(&p.locked, f32::from(off)), (&p.lit, light), (&p.pressed, press)] {
                let Some(x) = x.as_ref().filter(|_| t > 0.0) else { continue };
                let part = if x.part { l.part_of(x.at, self.art.files.size(id(&l.picture))) } else { Rect::new(0.0, 0.0, 1.0, 1.0) };
                let d = Drawn { picture: id(&x.picture), at: x.at, part, near: 255.0, alpha: t, light: x.light };
                self.sprite(&d, c.rect(x.at), WHITE, None);
            }
        }
    }

    /// Who has a marker now.
    fn marked(&self) -> Vec<usize> {
        let m = &self.th.marker;
        if m.picture.is_empty() {
            return Vec::new();
        }
        let all: Vec<usize> = (0..MAX_SEATS).filter(|s| self.seats[*s].used).collect();
        if all.len() as f32 <= m.people { all } else { vec![if self.seats[self.last].used { self.last } else { all[0] }] }
    }

    /// The markers of page `l` where they are now: those that stand on the
    /// scene behind it, or (`None`) those beside what somebody is at.
    fn walkers(&mut self, l: usize, on: Option<(&Rc<Scene>, usize, Cover)>, all: &mut Vec<(Drawn, Color)>) {
        let m = self.th.marker.clone();
        for seat in self.marked() {
            let Some(spot) = self.layers[l].memory.here[seat] else { continue };
            let backdrop = self.backdrop(&self.layers[l]);
            let stands = match &backdrop {
                Backdrop::Scene(s) => s.choose(&self.room()).and_then(|n| s.layouts[n].place(spot.id)?.stand.map(|p| (n, p))),
                _ => None,
            };
            let place = self.layers[l].memory.item[seat];
            let to = (self.layers[l].id, if place.is_none() { spot.id.at(spot.index) } else { place });
            let k = self.m.k;
            let before = std::mem::take(&mut self.walks[seat]);
            let mut w = before.clone();
            let goal: Option<(Option<(Id, usize)>, Point)> = match (on, stands) {
                (Some((s, n, _)), Some((_, p))) => Some((Some((id(&s.name), n)), p)),
                (None, None) if m.side != "none" && self.seats[seat].shown => {
                    self.beside(l, spot, &m).map(|p| (None, (p.0, p.1, 255.0)))
                }
                _ => None,
            };
            let Some((ground, goal)) = goal else {
                // it waits where it was, as long as that is the same ground
                let same = on.is_some_and(|(s, n, _)| before.on == Some((id(&s.name), n)));
                if same && stands.is_none() && m.side == "none" && !before.way.is_empty() {
                    self.show_marker(seat, &before, on.map(|o| o.2), &m, all);
                }
                self.walks[seat] = before;
                continue;
            };
            let speed = if let Some((.., c)) = on { m.speed * k / c.k } else { m.speed * k };
            if w.on != ground || w.way.is_empty() || self.calm {
                w = Walk { on: ground, to, way: vec![goal], since: self.now, seconds: 0.0, heading: (0.0, 1.0) };
            } else if w.to != to {
                // the rest of the way it is on, then on from there
                let t = self.way_of(&w);
                let (at, _) = scene::along(&w.way, scene::length(&w.way) * t);
                let mut way = vec![at];
                if let Some((s, n, _)) = on
                    && let Some(more) = s.layouts[n].walk(before.to.1, to.1)
                {
                    if t < 1.0 {
                        way.extend(w.way.last());
                    }
                    way.extend(more);
                } else {
                    way.push(goal);
                }
                way.dedup();
                let seconds = (scene::length(&way) / speed.max(1.0)).min(m.seconds);
                w = Walk { way, to, since: self.now, seconds, ..w };
            } else if let Some(end) = w.way.last_mut() {
                // (what it hangs at may be scrolled)
                *end = goal;
            }
            let (_, d) = scene::along(&w.way, scene::length(&w.way) * self.way_of(&w));
            if w.way.len() > 1 {
                w.heading = d;
            }
            self.show_marker(seat, &w, on.map(|o| o.2), &m, all);
            self.walks[seat] = w;
        }
    }

    /// How much of its way a marker has gone.
    fn way_of(&self, w: &Walk) -> f32 {
        if w.seconds <= 0.0 { 1.0 } else { ((self.now - w.since) as f32 / w.seconds).clamp(0.0, 1.0) }
    }

    /// Where the middle of a marker hangs beside something, inside the screen.
    fn beside(&self, l: usize, spot: Spot, m: &Marker) -> Option<(f32, f32)> {
        let r = self.spot_rect(l, spot)?;
        let (w, h, gap) = (self.m.px(m.w), self.m.px(m.h), self.m.px(m.gap));
        let (x, y) = r.center();
        let (x, y) = match &*m.side {
            "left" => (r.x - gap - w / 2.0, y),
            "right" => (r.right() + gap + w / 2.0, y),
            "above" => (x, r.y - gap - h / 2.0),
            _ => (x, r.bottom() + gap + h / 2.0),
        };
        let s = self.m.screen;
        Some((x.min(s.right() - w / 2.0).max(s.x + w / 2.0), y.min(s.bottom() - h / 2.0).max(s.y + h / 2.0)))
    }

    /// The pictures of one marker. On a scene its feet are at the place, on the
    /// screen its middle.
    fn show_marker(&mut self, seat: usize, w: &Walk, on: Option<Cover>, m: &Marker, all: &mut Vec<(Drawn, Color)>) {
        let t = self.way_of(w);
        // it comes to rest softly
        let eased = if on.is_some() { t } else { 1.0 - (1.0 - t).powi(3) };
        let ((x, y, near), _) = scene::along(&w.way, scene::length(&w.way) * eased);
        let k = on.map_or(1.0, |c| c.k);
        let (mw, mh) = (self.m.px(m.w) / k, self.m.px(m.h) / k);
        let (frames, rows) = (m.frames.max(1.0) as usize, m.rows.max(1.0) as usize);
        let gone = (self.now - w.since) as f32;
        self.moves |= t < 1.0;
        let col = if m.swings {
            // once there it swings out
            let after = gone - w.seconds;
            let still = self.calm || w.way.len() < 2 || after > 1.2;
            self.moves |= !still;
            let side = if w.heading.0 < 0.0 { 1.0 } else { -1.0 };
            let far = match still {
                true => 0.0,
                false if after < 0.0 => t * side,
                false => side * (1.0 - after / 1.2).powi(2) * (after * 9.0).cos(),
            };
            let middle = (frames - 1) as f32 / 2.0;
            (middle + far * middle).round().max(0.0) as usize
        } else if t < 1.0 {
            (gone * 12.0) as usize % frames
        } else {
            0
        };
        let row = if rows > 1 { scene::heading(w.heading, rows) } else { 0 };
        let part = scene::cell(col.min(frames - 1), frames, row, rows);
        let feet = if on.is_some() { 1.0 } else { 0.5 };
        let at = Rect::new(x - mw / 2.0, y - mh * feet, mw, mh);
        let one = |picture: &str, at, part, light| Drawn { picture: id(picture), at, part, near, alpha: 1.0, light };
        if !m.glow.is_empty() {
            let d = self.m.px(m.glow_w) / k;
            let c = at.center();
            all.push((one(&m.glow, Rect::new(c.0 - d / 2.0, c.1 - d / 2.0, d, d), Rect::new(0.0, 0.0, 1.0, 1.0), true), WHITE));
        }
        all.push((one(&m.picture, at, part, false), WHITE));
        let seat_pic = format!("{}.seat", m.picture);
        if self.art.known.contains_key(&id(&seat_pic)) || self.art.files.has(id(&seat_pic)) {
            all.push((one(&seat_pic, at, part, false), self.th.seats[seat % 12]));
        }
    }

    fn behind(&mut self, b: &Backdrop, alpha: f32, page: Option<usize>) {
        if alpha <= 0.0 {
            return;
        }
        if let Backdrop::Scene(s) = b {
            return self.stage(s, alpha, page);
        }
        let screen = self.m.screen;
        self.out.push(State { alpha, ..State::default() });
        if let Backdrop::Picture(name) = b {
            if let Some(seen) = self.art.look(id(name), self.now, self.fade()) {
                let (w, h) = seen.size;
                let k = (screen.w / w.max(1.0)).max(screen.h / h.max(1.0));
                let (pw, ph) = (screen.w / (w * k), screen.h / (h * k));
                let part = Rect::new((1.0 - pw) / 2.0, (1.0 - ph) / 2.0, pw, ph);
                self.moves |= seen.moves();
                for (pic, t) in seen.of {
                    self.out.cmds.push(Cmd::Picture { pic, at: screen, part, radius: 0.0, tint: faded(WHITE, t) });
                }
            }
        }
        if let Backdrop::Over(name) = b
            && let Some(seen) = self.art.look(id(name), self.now, 0.0)
        {
            let at = Rect::new(screen.x, screen.y, screen.h * 16.0 / 9.0, screen.h);
            for (pic, t) in seen.of {
                self.out.cmds.push(Cmd::Picture { pic, at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius: 0.0, tint: faded(WHITE, t) });
            }
        }
        if *b != Backdrop::Clear {
            let veil = self.th.veil;
            self.out.fill(screen, 0.0, veil);
        }
        self.out.pop();
    }

    fn compose(&mut self, tip: Option<(Rc<str>, Rect)>) {
        self.out.clear();
        self.floating.clear();
        self.lively = false;
        let screen = self.m.screen;
        let skin = self.skin.clone();
        // (what is behind the pages stays)
        let up = State { dy: -self.lift, ..State::default() };
        let base = self.layers.iter().rposition(|l| l.sheet.is_none());
        let mut new = base.map(|b| self.backdrop(&self.layers[b]));
        // until it is read, what was there before stays
        if let Some(b) = &new {
            if !self.is_missing(b) {
                self.before = new.clone();
            } else if self.before.is_some() {
                new = self.before.clone();
            }
        }
        // pages that change, with what is behind them
        let leaving = self.leaving.take();
        if let Some((old, c)) = &leaving {
            let t = self.part_of(c);
            let was = self.backdrop(old);
            if Some(&was) != new.as_ref() {
                // a scene covers what was there before
                let covered = matches!(new, Some(Backdrop::Scene(_)));
                self.behind(&was, if covered { 1.0 } else { 1.0 - t }, None);
            }
            if let Some(b) = &new {
                self.behind(b, if *b == was { 1.0 } else { t }, base);
            }
            if t < 1.0 {
                self.out.push(up);
                self.out.push(skin.motion(c.go, t, true, c.back, screen));
                self.out.append(&old.list);
                self.out.pop();
                self.out.pop();
            }
        } else if let Some(b) = &new {
            self.behind(b, 1.0, base);
        }
        if new != Some(Backdrop::Clear) {
            self.page_plate();
        }
        for l in base.unwrap_or(0)..self.layers.len() {
            let sheet = self.layers[l].sheet.is_some();
            let mut state = State::default();
            if let Some(c) = self.layers[l].enter {
                let t = if sheet {
                    if self.calm || self.th.quick <= 0.0 { 1.0 } else { ((self.now - c.since) as f32 / self.th.quick).clamp(0.0, 1.0) }
                } else {
                    self.part_of(&c)
                };
                state = skin.motion(c.go, t, false, c.back, screen);
                if t >= 1.0 {
                    self.layers[l].enter = None;
                    state = State::default();
                }
            }
            let beside = matches!(self.layers[l].sheet, Some(Place::Beside(_)));
            if sheet && !beside && self.layers[l].owner.is_none() {
                let dim = faded(self.th.dim, state.alpha);
                self.out.fill(screen, 0.0, dim);
            }
            self.out.push(up);
            self.out.push(state);
            let list = std::mem::take(&mut self.layers[l].list);
            self.out.append(&list);
            if l + 1 == self.layers.len() && state == State::default() && self.lift == 0.0 {
                self.out.places.clone_from(&list.places);
            }
            self.layers[l].list = list;
            self.out.pop();
            self.out.pop();
        }
        self.out.hour = self.hour;
        let (at, on) = (self.focused(self.last).filter(|_| self.lift == 0.0), self.layer_of(self.last));
        self.out.focus = at.and_then(|s| Some((s.id, self.spot_rect(on?, s)?)));
        self.leaving = leaving.filter(|(_, c)| self.part_of(c) < 1.0);
        if let Some(l) = base.filter(|_| self.th.marker.side != "none") {
            let mut all = Vec::new();
            self.walkers(self.layer_of(self.last).filter(|x| *x >= l).unwrap_or(l), None, &mut all);
            self.out.push(up);
            for (d, tint) in all {
                self.sprite(&d, d.at, tint, None);
            }
            self.out.pop();
        }
        self.tipped.clone_from(&tip);
        if let Some((text, mut r)) = tip {
            let gap = self.m.px(10.0);
            if self.several() {
                // it does not cover who else is there
                let (up, down) = token_reach(&self.th.token, &self.m, self.seats.iter().filter(|s| s.used).count());
                r = Rect::new(r.x, r.y - up, r.w, r.h + up + down);
            }
            let node = column(vec![crate::node::text(&text)]).most(720.0, 0.0).plate(Plate::Bubble);
            // where it covers the least of what can be pressed or read
            let (others, words) = self.layer_of(self.last).map_or_else(Default::default, |l| {
                let others: Vec<Rect> = self.candidates(l, self.last, NONE).into_iter().map(|c| c.1).collect();
                let words = self.words(l, &others);
                (others, words)
            });
            // (whoever touches it sees what is beside and below their finger, not what is above it)
            let finger = self.seats[self.last].held;
            let at = move |w: f32, h: f32, area: Rect| {
                let (cx, cy) = r.center();
                let across = |x: f32| x.min(area.right() - w).max(area.x);
                let down = |y: f32| y.min(area.bottom() - h).max(area.y);
                let (x, y) = (across(cx - w / 2.0), down(cy - h / 2.0));
                let (below, above, right, left) = (r.bottom() + gap, r.y - gap - h, r.right() + gap, r.x - gap - w);
                // place, and how much worse than the first ones
                let mut places = vec![(x, below, 0.0), (x, above, 0.0), (right, y, 0.0), (left, y, 0.0)];
                places.extend([r.y, r.bottom() - h].into_iter().flat_map(|y| [(right, down(y), 0.02), (left, down(y), 0.02)]));
                for far in (0..5).map(|n| n as f32 * 0.5) {
                    for x in [x, across(r.x), across(r.right() - w)] {
                        places.extend([(x, below + far * h, 0.02 + far * 0.15), (x, above - far * h, 0.02 + far * 0.15)]);
                    }
                }
                let cost = |p: &(f32, f32, f32)| {
                    let b = Rect::new(p.0, p.1, w, h);
                    let under = |o: &Rect| b.cut(o).area();
                    let out = (b.area() - b.cut(&area).area()).max(0.0);
                    let texts: f32 = words.iter().map(|(o, heading)| under(o) * if *heading { 20.0 } else { 0.6 }).sum();
                    let over = if finger && b.bottom() <= r.y { b.area() } else { 0.0 };
                    out * 100.0 + others.iter().map(under).sum::<f32>() + texts + over + under(&r) * 2.0 + b.area() * p.2
                };
                let mut best = places[0];
                for p in &places[1..] {
                    if cost(p) + 1.0 < cost(&best) {
                        best = *p;
                    }
                }
                Rect::new(across(best.0), down(best.1), w, h)
            };
            self.out.push(up);
            self.float(node, at, 1.0);
            self.out.pop();
        }
        let mut y = self.m.px(20.0);
        for (text, since, until) in self.notes.iter().map(|n| (n.text.clone(), n.since, n.until)).collect::<Vec<_>>() {
            let near = (self.now - since).min(until - self.now) as f32;
            let alpha = if self.calm { 1.0 } else { (near / 0.2).clamp(0.0, 1.0) };
            let node = row(vec![crate::node::text(&text)]).most(900.0, 0.0).plate(Plate::Bubble);
            let mut used = 0.0;
            self.float(
                node,
                |w, h, area| {
                    used = h;
                    Rect::new(area.x + (area.w - w) / 2.0, area.y + y, w, h)
                },
                alpha,
            );
            y += used + self.m.gap;
        }
        if self.pointers || self.pad_pointers {
            let d = self.m.px(44.0) * self.pointer_size;
            for seat in 0..MAX_SEATS {
                let s = &self.seats[seat];
                let own = match s.mode {
                    // (a phone without a mouse: nobody has moved it yet)
                    Mode::Mouse => self.pointers && !(self.screen.touch && s.pointer == (0.0, 0.0)),
                    Mode::Pad | Mode::Keys => self.pad_pointers,
                    Mode::Touch => false,
                };
                if s.used && own && !s.finger {
                    let (x, y) = (s.pointer.0, s.pointer.1 - self.lift);
                    let pic = self.art.sign(Sign::Pointer, d);
                    let tint = if self.several() { self.th.seats[seat] } else { WHITE };
                    self.out.picture(pic, Rect::new(x - d * 0.15, y - d * 0.09, d, d), 0.0, tint);
                }
            }
        }
    }

    /// The ground of all pages, if the skin has one.
    fn page_plate(&mut self) {
        let l = self.th.look(Plate::Page);
        if l.fill[3] == 0 && l.picture.is_empty() {
            return;
        }
        let (scrolls, mut slides) = (HashMap::new(), HashMap::new());
        let mut p = Painter::new((&self.th, &self.m), &mut self.fonts, &mut self.art, &scrolls, &mut slides, self.now);
        p.out = std::mem::take(&mut self.out);
        p.plate(self.m.screen, Plate::Page, 0.0, false, false);
        self.out = p.out;
    }

    // ---- checks ----

    /// Texts on the page a person sees, as last painted.
    pub fn texts(&self) -> &[Painted] {
        self.layers.last().map_or(&[], |l| &l.texts)
    }

    /// What has a ring around it on the page a person sees, as last painted.
    pub fn ringed(&self) -> &[Rect] {
        self.layers.last().map_or(&[], |l| &l.ringed)
    }

    /// Texts that lie over the page, messages and help, as last painted.
    pub fn floating(&self) -> &[Painted] {
        &self.floating
    }

    /// This text can be read somewhere, for tests.
    pub fn explained(&self, text: &str) -> bool {
        text.is_empty() || self.texts().iter().chain(&self.floating).any(|t| &*t.text == text)
    }

    /// Everything of the page together is one window, because its parts need more room than there is.
    /// For tests.
    pub fn moves_as_a_whole(&self) -> bool {
        self.layers.last().is_some_and(|l| l.sheet.is_none() && l.tree.find(WHOLE.into()).is_some())
    }

    /// Mistakes of the arrangement: cut or tiny text, things on top of each
    /// other or outside, targets too small for a finger, ids used twice.
    /// For tests; paint first.
    pub fn problems(&self) -> Vec<String> {
        let Some(l) = self.layers.last() else { return Vec::new() };
        let mut out: Vec<String> = l.tree.twice.iter().map(|i| format!("id used twice: {i:?}")).collect();
        let t = &l.tree;
        for x in l.texts.iter().chain(&self.floating) {
            if !x.fits {
                out.push(format!("text does not fit: {:?} at {:?}, size {}", x.text, x.at, x.size));
            }
        }
        for (i, a) in l.texts.iter().enumerate() {
            for b in &l.texts[i + 1..] {
                if a.at.overlaps(&b.at, 2.0) {
                    out.push(format!("texts cover each other: {:?} and {:?}", a.text, b.text));
                }
            }
        }
        for (i, it) in t.items.iter().enumerate() {
            if it.gone {
                continue;
            }
            if let Some(p) = t.items.get(it.parent)
                && !p.is_window()
                && it.node.float.is_none()
                && it.rect.w > 0.0
                && !p.rect.holds(&it.rect, 1.5)
            {
                out.push(format!("{:?} sticks out of {:?}: {:?} {:?}", it.node.kind, p.node.kind, it.rect, p.rect));
            }
            if !matches!(it.node.kind, Kind::Stack) {
                let kids: Vec<usize> = it.kids.iter().copied().filter(|k| !t.items[*k].gone).collect();
                for (n, a) in kids.iter().enumerate() {
                    for b in &kids[n + 1..] {
                        if t.items[*a].rect.overlaps(&t.items[*b].rect, 1.5) {
                            out.push(format!("{:?} covers {:?}", t.items[*a].node.kind, t.items[*b].node.kind));
                        }
                    }
                }
            }
            if it.can_focus() {
                let r = t.items[it.target].rect;
                let exact = matches!(it.node.h, Len::Units(_));
                if !exact && (r.w + 0.5 < self.m.finger || r.h + 0.5 < self.m.target.min(self.m.finger.max(1.0))) {
                    out.push(format!("too small to touch: {:?} {:?} {r:?}", it.node.kind, i));
                }
            }
        }
        out
    }

    /// Pairs of things on this person's page with no way from the first to
    /// the second by stick alone.
    pub fn unreachable(&mut self, seat: usize) -> Vec<(Id, Id)> {
        let Some(l) = self.layer_of(seat) else { return Vec::new() };
        self.ready(l);
        // (what only stands beside a value is reached from there, see `step`)
        let (all, ways) = self.ways(l, seat, false);
        let name = |i: usize| self.layers[l].tree.items[i].node.id;
        let mut out = Vec::new();
        for from in &all {
            let seen = reached(&ways, *from);
            out.extend(all.iter().filter(|to| !seen.contains(to)).map(|to| (name(*from), name(*to))));
        }
        out
    }

    /// Can one get from here to there without a push to the side at the end of a value?
    fn is_led_to(&mut self, l: usize, seat: usize, from: Spot, to: Spot) -> bool {
        let t = &self.layers[l].tree;
        let (Some(from), Some(to)) = (t.find(from.id), t.find(to.id)) else { return false };
        reached(&self.ways(l, seat, true).1, from).contains(&to)
    }

    /// Everything on this person's page, and where one push leads from each. `values_stop`: without
    /// those to the side on a control whose value they change.
    fn ways(&mut self, l: usize, seat: usize, values_stop: bool) -> (Vec<usize>, HashMap<usize, Vec<usize>>) {
        let all: Vec<usize> = (0..self.layers[l].tree.items.len()).filter(|i| self.allowed(l, *i, seat)).collect();
        let kept = (self.layers[l].memory.clone(), std::mem::take(&mut self.seats[seat].aim));
        // every step depends on what was scrolled to, so really walk
        let mut ways: HashMap<usize, Vec<usize>> = HashMap::new();
        for i in &all {
            for dir in DIRS {
                if values_stop && matches!(dir, Dir::Left | Dir::Right) && self.keeps_sideways(l, *i) {
                    continue;
                }
                let id = self.layers[l].tree.items[*i].node.id;
                let last = match &self.layers[l].tree.items[*i].node.kind {
                    Kind::Rows(r) => r.count - 1,
                    _ => 0,
                };
                // lists are left at their ends
                for index in if last > 0 { vec![0, last] } else { vec![0] } {
                    self.reveal(l, Spot { id, index });
                    for s in self.layers[l].memory.scrolls.values_mut() {
                        s.at = s.to;
                    }
                    if let Some(to) = self.neighbour(l, seat, Spot { id, index }, dir, false)
                        && let Some(j) = self.layers[l].tree.find(to.id)
                    {
                        ways.entry(*i).or_default().push(j);
                    }
                }
            }
        }
        (self.layers[l].memory, self.seats[seat].aim) = kept;
        (all, ways)
    }
}

/// Where one gets from here, this place itself among it.
fn reached(ways: &HashMap<usize, Vec<usize>>, from: usize) -> Vec<usize> {
    let (mut seen, mut open) = (vec![from], vec![from]);
    while let Some(i) = open.pop() {
        for j in ways.get(&i).into_iter().flatten() {
            if !seen.contains(j) {
                seen.push(*j);
                open.push(*j);
            }
        }
    }
    seen
}

fn group_id(t: &Tree, i: usize) -> Id {
    if t.items[i].node.id.is_none() { Id(i as u64 + 1) } else { t.items[i].node.id }
}

/// On a step, inside the limits.
fn slid(v: f32, from: f32, to: f32, step: f32) -> f32 {
    let step = parts::stride(v, from, to, step);
    let v = if step > 0.0 { from + ((v - from) / step).round() * step } else { v };
    v.clamp(from.min(to), to.max(from))
}
