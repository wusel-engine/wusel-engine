//! Every colour, size, font, frame and sound of the interface, in one plain
//! struct, and the same as a text file.
//!
//! Sizes are *units*: pixels of a screen 1080 pixels high.
//!
//! ```
//! let mut t = wusel_ui::theme::Theme::default();
//! t.read("name = night\nbutton.fill = 203040\ntext.title.size = 80 # large").unwrap();
//! assert_eq!(t.looks[wusel_ui::theme::Plate::Button as usize].fill, [0x20, 0x30, 0x40, 255]);
//! ```

use crate::draw::{CLEAR, Color, WHITE};

/// What a text is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    /// The name of a page.
    Title,
    /// Above a part of a page.
    Head,
    /// On buttons, names.
    Label,
    #[default]
    Body,
    Note,
    /// Numbers under each other.
    Table,
}

pub const ROLES: [(Role, &str); 6] = [
    (Role::Title, "title"),
    (Role::Head, "head"),
    (Role::Label, "label"),
    (Role::Body, "body"),
    (Role::Note, "note"),
    (Role::Table, "table"),
];

/// What a box is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Plate {
    /// Behind a part of a page.
    Panel,
    /// Lies over a page: dialogs, open lists, the keyboard.
    Sheet,
    /// Along an edge of the screen.
    Bar,
    Button,
    /// The one button a page is about.
    Main,
    /// A button that is only its text.
    Quiet,
    Card,
    /// A line of a list or table.
    Row,
    /// Where text is typed; the groove of sliders and switches.
    Field,
    /// Around all options that lie side by side.
    Strip,
    /// One of these options.
    Tab,
    /// A key of the keyboard on the screen.
    Key,
    /// Tooltips and messages.
    Bubble,
    /// Behind everything on a page that has no picture of its own.
    Page,
    /// The way a slider or switch moves in …
    Groove,
    /// … and the part of it that is filled.
    Level,
    /// What moves there.
    Knob,
    /// A scroll bar: its way and its handle.
    Rail,
    Grip,
}

/// How many plates there are.
pub const PLATE_COUNT: usize = 19;

pub const PLATES: [(Plate, &str); PLATE_COUNT] = [
    (Plate::Panel, "panel"),
    (Plate::Sheet, "sheet"),
    (Plate::Bar, "bar"),
    (Plate::Button, "button"),
    (Plate::Main, "main"),
    (Plate::Quiet, "quiet"),
    (Plate::Card, "card"),
    (Plate::Row, "row"),
    (Plate::Field, "field"),
    (Plate::Strip, "strip"),
    (Plate::Tab, "tab"),
    (Plate::Key, "key"),
    (Plate::Bubble, "bubble"),
    (Plate::Page, "page"),
    (Plate::Groove, "groove"),
    (Plate::Level, "level"),
    (Plate::Knob, "knob"),
    (Plate::Rail, "rail"),
    (Plate::Grip, "grip"),
];

#[derive(Clone, Debug, PartialEq)]
pub struct TextLook {
    /// Names of fonts, see `Fonts::chain`.
    pub fonts: String,
    /// The same for emphasised parts.
    pub strong: String,
    pub size: f32,
    /// Text that does not fit gets smaller down to this.
    pub min: f32,
    /// Distance of the lines as a part of the size.
    pub line: f32,
    /// Between letters, as a part of the size.
    pub gap: f32,
    /// Letters with a rim.
    pub outline: f32,
    pub outline_color: Color,
    /// Letters with a shadow, moved down by this much.
    pub drop: f32,
    pub drop_color: Color,
    pub even_digits: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub fill: Color,
    /// At the lower edge.
    pub fill2: Color,
    pub ink: Color,
    /// Less important text.
    pub note: Color,
    pub line: f32,
    pub line_color: Color,
    pub radius: f32,
    /// A thick lower edge.
    pub depth: f32,
    pub depth_color: Color,
    /// How far the shadow reaches.
    pub shadow: f32,
    pub shadow_color: Color,
    /// The box has no edge but fades out over this distance.
    pub soft: f32,
    /// It does so in billows of this size, like mist; a frame picture lies on
    /// top of it.
    pub billow: f32,
    /// Between the edge and what is inside.
    pub pad_x: f32,
    pub pad_y: f32,
    /// A frame picture instead of the colours: its name, how much of its
    /// edges (in its own pixels) is not stretched, and units per pixel.
    pub picture: String,
    /// The same with the focus, chosen, and pressed; empty: the normal one,
    /// coloured by the `fill` of that state.
    pub picture_focus: String,
    pub picture_chosen: String,
    pub picture_down: String,
    pub edge: f32,
    pub edge_scale: f32,
}

/// A picture that goes with whoever moves the focus: a settler, a lantern.
/// Sizes in units.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    /// `frames` pictures side by side, a row for each heading (the first to
    /// the right, then clockwise). A picture `<name>.seat` of the same kind lies
    /// over it in the person's colour. Empty: there is none.
    pub picture: String,
    pub frames: f32,
    pub rows: f32,
    pub w: f32,
    pub h: f32,
    /// Light around it, added to what is there, and how wide.
    pub glow: String,
    pub glow_w: f32,
    /// Where it hangs beside an entry: `left`, `right`, `above`, `below`, so
    /// far away. On a scene it stands where the place says (`stand`) and walks
    /// along the roads; what has no such place has it at this side, or with
    /// `none` it stays where it was.
    pub side: String,
    pub gap: f32,
    /// It is there after so many seconds at most, and no faster than this.
    pub seconds: f32,
    pub speed: f32,
    /// With more people than this there is only one: of whoever moved last.
    pub people: f32,
    /// Its frames are no steps but how far it swings: all to the left, straight
    /// in the middle, all to the right.
    pub swings: bool,
}

/// With several people each has a small token with their colour and number at
/// what they are on.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    /// White where the person's colour shall be. A picture `<name>.rim` lies
    /// over it as it is. Empty: a disc.
    pub picture: String,
    pub w: f32,
    pub h: f32,
    /// How much of it stands above the entry, 0 to 1. With 1 it stands on its
    /// upper edge and a second row on the first; else the second row is at the
    /// lower edge.
    pub rise: f32,
    /// Where the row is: 0 at the left end, 1 at the right end.
    pub along: f32,
    /// At most so many in a row. The last of two rows is a number if there are
    /// still more people.
    pub row: f32,
    /// The middle of the number in the token, from 0 to 1.
    pub number_x: f32,
    pub number_y: f32,
    /// A ring in their colours, too, around what up to three people are on.
    pub rings: bool,
}

impl Default for Token {
    fn default() -> Self {
        Token { picture: String::new(), w: 34.0, h: 34.0, rise: 0.62, along: 1.0, row: 6.0, number_x: 0.5, number_y: 0.5, rings: true }
    }
}

impl Default for Marker {
    fn default() -> Self {
        Marker {
            picture: String::new(),
            frames: 1.0,
            rows: 1.0,
            w: 64.0,
            h: 64.0,
            glow: String::new(),
            glow_w: 400.0,
            side: "none".into(),
            gap: 8.0,
            seconds: 0.6,
            speed: 900.0,
            people: 4.0,
            swings: false,
        }
    }
}

/// What changes about a box in a state; `None`: nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tint {
    pub fill: Option<Color>,
    pub ink: Option<Color>,
    pub note: Option<Color>,
    pub line_color: Option<Color>,
}

/// Sounds by name; empty: none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sounds {
    pub focus: String,
    pub press: String,
    pub change: String,
    pub back: String,
    pub key: String,
    pub refused: String,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub name: String,
    /// By `Role`.
    pub texts: [TextLook; 6],
    /// By `Plate`.
    pub looks: [Look; PLATE_COUNT],
    /// Where somebody is.
    pub focus: Tint,
    /// What is chosen.
    pub chosen: Tint,
    /// While it is pressed.
    pub down: Tint,
    /// How visible things are that cannot be used.
    pub off: f32,
    pub accent: Color,
    pub good: Color,
    pub warn: Color,
    /// Thickness of the ring around the focus and its distance.
    pub ring: f32,
    pub ring_gap: f32,
    /// For one person; several have their own colours.
    pub ring_color: Color,
    /// A thin line on both sides of the ring, to be seen on every ground.
    pub ring_edge: Color,
    /// The focused thing moves up by this.
    pub lift: f32,
    /// The colour of each person, and of text on it.
    pub seats: [Color; 12],
    pub seat_inks: [Color; 12],
    /// Pictures of signs are called this and a dot and their name
    /// (`sign.check`), in their own colours; those that are missing are drawn
    /// in the colour of the text.
    pub signs: String,
    pub marker: Marker,
    pub token: Token,
    /// The picture behind pages. Empty: the application's own, such as a
    /// running match.
    pub backdrop: String,
    /// Laid over what is behind the page.
    pub veil: Color,
    /// How pages change: cut, fade, slide, rise, or flight (the page fades
    /// and the application moves its camera).
    pub go: String,
    /// The default arrangement puts what a page is about on a `Panel` …
    pub panels: bool,
    /// … and long lists of settings become no wider than this.
    pub page_width: f32,
    /// Dark or light button pictures.
    pub dark_hints: bool,
    /// Show the "confirm" button on the focused thing itself.
    pub confirm_badge: bool,
    /// Height of buttons and rows.
    pub target: f32,
    pub gap: f32,
    /// Of scroll bars.
    pub bar: f32,
    /// Over the page behind a dialog.
    pub dim: Color,
    /// Seconds a change of pages takes.
    pub travel: f32,
    /// Seconds for small movements.
    pub quick: f32,
    pub sounds: Sounds,
}

/// A place in the theme that a text file can set.
pub enum Field<'a> {
    Num(&'a mut f32),
    Color(&'a mut Color),
    Maybe(&'a mut Option<Color>),
    Word(&'a mut String),
    Flag(&'a mut bool),
}

const INK: Color = [0x24, 0x1c, 0x14, 255];
const PAPER: Color = [0xf6, 0xef, 0xdd, 255];

impl Default for Look {
    fn default() -> Self {
        Look {
            fill: PAPER,
            fill2: PAPER,
            ink: INK,
            note: [0x5c, 0x4a, 0x38, 255],
            line: 0.0,
            line_color: CLEAR,
            radius: 8.0,
            depth: 0.0,
            depth_color: CLEAR,
            shadow: 0.0,
            shadow_color: [0, 0, 0, 90],
            soft: 0.0,
            billow: 0.0,
            pad_x: 20.0,
            pad_y: 8.0,
            picture: String::new(),
            picture_focus: String::new(),
            picture_chosen: String::new(),
            picture_down: String::new(),
            edge: 0.0,
            edge_scale: 1.0,
        }
    }
}

impl Default for TextLook {
    fn default() -> Self {
        TextLook {
            fonts: "regular, chinese".into(),
            strong: "bold, chinese!".into(),
            size: 28.0,
            min: 23.0,
            line: 1.3,
            gap: 0.0,
            outline: 0.0,
            outline_color: CLEAR,
            drop: 0.0,
            drop_color: CLEAR,
            even_digits: false,
        }
    }
}

/// Paper and ink, without any pictures.
impl Default for Theme {
    fn default() -> Self {
        let bold = |size: f32, min: f32, line: f32| TextLook {
            fonts: "bold, chinese!".into(),
            size,
            min,
            line,
            ..TextLook::default()
        };
        let look = Look::default();
        let none = Look { fill: CLEAR, fill2: CLEAR, pad_x: 0.0, pad_y: 0.0, ..look.clone() };
        let button = Look { fill: [0xe9, 0xde, 0xc2, 255], fill2: [0xe9, 0xde, 0xc2, 255], shadow: 6.0, ..look.clone() };
        let dark = Look { fill: INK, fill2: INK, ink: PAPER, note: [0xd8, 0xc9, 0xa8, 255], ..button.clone() };
        let field = Look { fill: WHITE, fill2: WHITE, line: 2.0, line_color: [0x8a, 0x76, 0x5c, 255], pad_x: 16.0, ..look.clone() };
        let mut looks: [Look; PLATE_COUNT] = std::array::from_fn(|_| look.clone());
        for (plate, l) in [
            (Plate::Panel, Look { pad_x: 28.0, pad_y: 24.0, shadow: 14.0, ..look.clone() }),
            (Plate::Sheet, Look { pad_x: 32.0, pad_y: 28.0, shadow: 30.0, ..look.clone() }),
            (Plate::Bar, Look { radius: 0.0, pad_x: 48.0, pad_y: 12.0, ..look.clone() }),
            (Plate::Button, button.clone()),
            (Plate::Main, dark),
            (Plate::Quiet, Look { pad_x: 14.0, pad_y: 6.0, ..none.clone() }),
            (Plate::Card, Look { pad_x: 12.0, pad_y: 12.0, ..button.clone() }),
            (Plate::Row, Look { fill: [255, 255, 255, 120], fill2: [255, 255, 255, 120], shadow: 0.0, ..button.clone() }),
            (Plate::Field, field),
            (Plate::Strip, Look { pad_x: 4.0, pad_y: 4.0, shadow: 0.0, ..button.clone() }),
            (Plate::Tab, Look { pad_x: 22.0, pad_y: 6.0, ..none.clone() }),
            (Plate::Key, Look { pad_x: 10.0, ..button.clone() }),
            (Plate::Bubble, Look { shadow: 12.0, ..look.clone() }),
            (Plate::Page, none.clone()),
            (Plate::Groove, Look { fill: [0x8a, 0x76, 0x5c, 255], fill2: [0x8a, 0x76, 0x5c, 255], radius: 99.0, ..none.clone() }),
            (Plate::Level, Look { fill: [0x2c, 0x78, 0x34, 255], fill2: [0x2c, 0x78, 0x34, 255], radius: 99.0, ..none.clone() }),
            (Plate::Knob, Look { fill: WHITE, fill2: WHITE, line: 3.0, line_color: INK, radius: 99.0, ..none.clone() }),
            (Plate::Rail, Look { fill: [0, 0, 0, 40], fill2: [0, 0, 0, 40], radius: 99.0, ..none.clone() }),
            (Plate::Grip, Look { fill: [0x5c, 0x4a, 0x38, 255], fill2: [0x5c, 0x4a, 0x38, 255], radius: 99.0, ..none.clone() }),
        ] {
            looks[plate as usize] = l;
        }
        Theme {
            name: "plain".into(),
            texts: [
                bold(64.0, 36.0, 1.15),
                bold(36.0, 26.0, 1.2),
                bold(28.0, 23.0, 1.25),
                TextLook::default(),
                TextLook { size: 25.0, ..TextLook::default() },
                TextLook { even_digits: true, ..TextLook::default() },
            ],
            looks,
            focus: Tint { fill: Some([0xf8, 0xb9, 0x2c, 255]), ink: Some(INK), note: Some(INK), line_color: None },
            chosen: Tint { fill: Some(INK), ink: Some(PAPER), note: Some(PAPER), line_color: None },
            down: Tint { fill: Some([0xd9, 0x98, 0x10, 255]), ink: Some(INK), note: Some(INK), line_color: None },
            off: 0.45,
            accent: [0xb8, 0x2c, 0x1c, 255],
            good: [0x2c, 0x78, 0x34, 255],
            warn: [0xa8, 0x48, 0x08, 255],
            ring: 5.0,
            ring_gap: 2.0,
            ring_color: WHITE,
            ring_edge: [0x24, 0x1c, 0x14, 200],
            lift: 0.0,
            seats: SEATS,
            seat_inks: std::array::from_fn(|i| ink_on(SEATS[i])),
            signs: "sign".into(),
            marker: Marker::default(),
            token: Token::default(),
            backdrop: String::new(),
            veil: CLEAR,
            go: "slide".into(),
            panels: true,
            page_width: 1500.0,
            dark_hints: true,
            confirm_badge: false,
            target: 64.0,
            gap: 14.0,
            bar: 12.0,
            dim: [10, 14, 24, 150],
            travel: 0.35,
            quick: 0.12,
            sounds: Sounds {
                focus: "focus".into(),
                press: "press".into(),
                change: "change".into(),
                back: "back".into(),
                key: "key".into(),
                refused: "refused".into(),
                note: "note".into(),
            },
        }
    }
}

/// Twelve colours that can be told apart.
pub const SEATS: [Color; 12] = [
    [0xd6, 0x2e, 0x26, 255],
    [0x20, 0x5c, 0xc8, 255],
    [0x1f, 0x7f, 0x3a, 255],
    [0xf2, 0xc0, 0x1e, 255],
    [0x7a, 0x3c, 0xb4, 255],
    [0xf0, 0x80, 0x1e, 255],
    [0x1c, 0xb4, 0xc4, 255],
    [0xf0, 0x74, 0xb0, 255],
    [0x74, 0x48, 0x28, 255],
    [0x9c, 0xd0, 0x2c, 255],
    [0xe8, 0xe8, 0xe8, 255],
    [0x30, 0x34, 0x44, 255],
];

/// Black or white, whichever is easier to read on `c`.
pub fn ink_on(c: Color) -> Color {
    let dark = [0x18, 0x14, 0x10, 255];
    if contrast(WHITE, c) >= contrast(dark, c) { WHITE } else { dark }
}

/// How well two colours can be told apart: 1 not at all, 21 black on white,
/// 4.5 is enough for text.
pub fn contrast(a: Color, b: Color) -> f32 {
    let light = |c: Color| {
        let l = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * l(c[0]) + 0.7152 * l(c[1]) + 0.0722 * l(c[2])
    };
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Theme {
    pub fn look(&self, s: Plate) -> &Look {
        &self.looks[s as usize]
    }

    /// Every value with its name in the file.
    pub fn fields(&mut self, f: &mut dyn FnMut(&str, Field)) {
        use Field as F;
        f("name", F::Word(&mut self.name));
        for (role, n) in ROLES {
            let t = &mut self.texts[role as usize];
            let mut g = |k: &str, v: Field| f(&format!("text.{n}.{k}"), v);
            g("fonts", F::Word(&mut t.fonts));
            g("strong", F::Word(&mut t.strong));
            g("size", F::Num(&mut t.size));
            g("min", F::Num(&mut t.min));
            g("line", F::Num(&mut t.line));
            g("gap", F::Num(&mut t.gap));
            g("outline", F::Num(&mut t.outline));
            g("outline_color", F::Color(&mut t.outline_color));
            g("drop", F::Num(&mut t.drop));
            g("drop_color", F::Color(&mut t.drop_color));
            g("even_digits", F::Flag(&mut t.even_digits));
        }
        for (plate, n) in PLATES {
            let l = &mut self.looks[plate as usize];
            let mut g = |k: &str, v: Field| f(&format!("{n}.{k}"), v);
            g("fill", F::Color(&mut l.fill));
            g("fill2", F::Color(&mut l.fill2));
            g("ink", F::Color(&mut l.ink));
            g("note", F::Color(&mut l.note));
            g("line", F::Num(&mut l.line));
            g("line_color", F::Color(&mut l.line_color));
            g("radius", F::Num(&mut l.radius));
            g("depth", F::Num(&mut l.depth));
            g("depth_color", F::Color(&mut l.depth_color));
            g("shadow", F::Num(&mut l.shadow));
            g("shadow_color", F::Color(&mut l.shadow_color));
            g("soft", F::Num(&mut l.soft));
            g("billow", F::Num(&mut l.billow));
            g("pad_x", F::Num(&mut l.pad_x));
            g("pad_y", F::Num(&mut l.pad_y));
            g("picture", F::Word(&mut l.picture));
            g("picture_focus", F::Word(&mut l.picture_focus));
            g("picture_chosen", F::Word(&mut l.picture_chosen));
            g("picture_down", F::Word(&mut l.picture_down));
            g("edge", F::Num(&mut l.edge));
            g("edge_scale", F::Num(&mut l.edge_scale));
        }
        for (n, t) in [("focus", &mut self.focus), ("chosen", &mut self.chosen), ("down", &mut self.down)] {
            f(&format!("{n}.fill"), F::Maybe(&mut t.fill));
            f(&format!("{n}.ink"), F::Maybe(&mut t.ink));
            f(&format!("{n}.note"), F::Maybe(&mut t.note));
            f(&format!("{n}.line_color"), F::Maybe(&mut t.line_color));
        }
        f("off", F::Num(&mut self.off));
        f("accent", F::Color(&mut self.accent));
        f("good", F::Color(&mut self.good));
        f("warn", F::Color(&mut self.warn));
        f("ring", F::Num(&mut self.ring));
        f("ring_gap", F::Num(&mut self.ring_gap));
        f("ring_color", F::Color(&mut self.ring_color));
        f("ring_edge", F::Color(&mut self.ring_edge));
        f("lift", F::Num(&mut self.lift));
        for (i, c) in self.seats.iter_mut().enumerate() {
            f(&format!("seat.{}", i + 1), F::Color(c));
        }
        for (i, c) in self.seat_inks.iter_mut().enumerate() {
            f(&format!("seat_ink.{}", i + 1), F::Color(c));
        }
        {
            let m = &mut self.marker;
            let mut g = |k: &str, v: Field| f(&format!("marker.{k}"), v);
            g("picture", F::Word(&mut m.picture));
            g("glow", F::Word(&mut m.glow));
            g("frames", F::Num(&mut m.frames));
            g("rows", F::Num(&mut m.rows));
            g("w", F::Num(&mut m.w));
            g("h", F::Num(&mut m.h));
            g("glow_w", F::Num(&mut m.glow_w));
            g("side", F::Word(&mut m.side));
            g("gap", F::Num(&mut m.gap));
            g("seconds", F::Num(&mut m.seconds));
            g("speed", F::Num(&mut m.speed));
            g("people", F::Num(&mut m.people));
            g("swings", F::Flag(&mut m.swings));
        }
        {
            let t = &mut self.token;
            let mut g = |k: &str, v: Field| f(&format!("token.{k}"), v);
            g("picture", F::Word(&mut t.picture));
            g("w", F::Num(&mut t.w));
            g("h", F::Num(&mut t.h));
            g("rise", F::Num(&mut t.rise));
            g("along", F::Num(&mut t.along));
            g("row", F::Num(&mut t.row));
            g("number_x", F::Num(&mut t.number_x));
            g("number_y", F::Num(&mut t.number_y));
            g("rings", F::Flag(&mut t.rings));
        }
        f("signs", F::Word(&mut self.signs));
        f("backdrop", F::Word(&mut self.backdrop));
        f("veil", F::Color(&mut self.veil));
        f("go", F::Word(&mut self.go));
        f("panels", F::Flag(&mut self.panels));
        f("page_width", F::Num(&mut self.page_width));
        f("dark_hints", F::Flag(&mut self.dark_hints));
        f("confirm_badge", F::Flag(&mut self.confirm_badge));
        f("target", F::Num(&mut self.target));
        f("gap", F::Num(&mut self.gap));
        f("bar", F::Num(&mut self.bar));
        f("dim", F::Color(&mut self.dim));
        f("travel", F::Num(&mut self.travel));
        f("quick", F::Num(&mut self.quick));
        let s = &mut self.sounds;
        f("sound.focus", F::Word(&mut s.focus));
        f("sound.press", F::Word(&mut s.press));
        f("sound.change", F::Word(&mut s.change));
        f("sound.back", F::Word(&mut s.back));
        f("sound.key", F::Word(&mut s.key));
        f("sound.refused", F::Word(&mut s.refused));
        f("sound.note", F::Word(&mut s.note));
    }

    /// Change what a text file names: `name = value` per line, `#` begins a
    /// comment, colours are `rrggbb` or `rrggbbaa`. Setting `fill` sets
    /// `fill2` too unless that follows.
    pub fn read(&mut self, file: &str) -> Result<(), String> {
        for (n, line) in file.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let wrong = |what: &str| format!("line {}: {what}", n + 1);
            let (key, value) = line.split_once('=').ok_or_else(|| wrong("no \"=\""))?;
            self.set(key.trim(), value.trim()).map_err(|e| wrong(&e))?;
        }
        Ok(())
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        let mut found = Err(format!("no such value: {key}"));
        let second = key.strip_suffix(".fill").map(|k| format!("{k}.fill2"));
        self.fields(&mut |k, field| {
            if k != key && Some(k) != second.as_deref() {
                return;
            }
            let bad = || format!("not a value for {key}: {value}");
            let done = match field {
                Field::Num(v) => value.parse::<f32>().ok().filter(|x| x.is_finite() && x.abs() < 1e4).map(|x| *v = x),
                Field::Color(v) => color(value).map(|x| *v = x),
                Field::Maybe(v) if value == "none" => {
                    *v = None;
                    Some(())
                }
                Field::Maybe(v) => color(value).map(|x| *v = Some(x)),
                Field::Word(v) => {
                    *v = value.into();
                    Some(())
                }
                Field::Flag(v) => value.parse().ok().map(|x| *v = x),
            };
            match done {
                None => found = Err(bad()),
                Some(()) if k == key => found = Ok(()),
                Some(()) => {}
            }
        });
        found
    }

    pub fn write(&self) -> String {
        let mut out = String::new();
        self.clone().fields(&mut |k, field| {
            let v = match field {
                Field::Num(v) => v.to_string(),
                Field::Color(v) => hex(*v),
                Field::Maybe(v) => v.map_or("none".into(), hex),
                Field::Word(v) => v.clone(),
                Field::Flag(v) => v.to_string(),
            };
            out.push_str(&format!("{k} = {v}\n"));
        });
        out
    }
}

fn hex(c: Color) -> String {
    let s: String = c.iter().map(|b| format!("{b:02x}")).collect();
    if c[3] == 255 { s[..6].into() } else { s }
}

pub(crate) fn color(s: &str) -> Option<Color> {
    if !s.is_ascii() || (s.len() != 6 && s.len() != 8) {
        return None;
    }
    let mut c = [255; 4];
    for (i, v) in c.iter_mut().enumerate().take(s.len() / 2) {
        *v = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_survives_its_file() {
        let mut t = Theme { name: "x".into(), ..Theme::default() };
        t.looks[3].picture = "wood".into();
        t.focus.fill = None;
        t.dim = [1, 2, 3, 4];
        let mut back = Theme::default();
        back.read(&t.write()).unwrap();
        assert_eq!(back, t);
    }

    #[test]
    fn mistakes_are_named_with_their_line() {
        let mut t = Theme::default();
        assert_eq!(t.read("ring = 3\n\nrign = 3").unwrap_err(), "line 3: no such value: rign");
        assert!(t.read("accent = red").unwrap_err().starts_with("line 1: not a value"));
        assert!(t.read("accent = ääääää").is_err());
        assert!(t.read("off").is_err());
    }

    #[test]
    fn text_on_people_and_boxes_can_be_read() {
        let t = Theme::default();
        for i in 0..12 {
            assert!(contrast(t.seats[i], t.seat_inks[i]) >= 4.5, "seat {i}: {}", contrast(t.seats[i], t.seat_inks[i]));
        }
        // from the groove on nothing is written on them
        for (s, n) in PLATES.into_iter().take(Plate::Groove as usize) {
            let l = t.look(s);
            if l.fill[3] == 255 {
                assert!(contrast(l.fill, l.ink) >= 4.5 && contrast(l.fill, l.note) >= 4.5, "{n}");
            }
        }
    }
}
