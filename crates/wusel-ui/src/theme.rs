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

use crate::{
    draw::{CLEAR, Color, WHITE},
    geom::Sides,
    node::Node,
};
use wusel_input::draw::Image;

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
    /// About how wide a letter is, as a part of the size: for whoever has to know before anything is
    /// measured.
    pub wide: f32,
    /// Letters with a rim.
    pub outline: f32,
    pub outline_color: Color,
    /// Letters with a shadow, moved down by this much.
    pub drop: f32,
    pub drop_color: Color,
    pub even_digits: bool,
    /// How they are made: one of `Theme::letters`, or empty.
    pub letters: String,
}

/// How letters are made: cut into stone, gilded, burnt into wood. For names
/// and titles in the colour their box gives them; small text stays plain.
/// Sizes in units. In a file: `letters.gilded.top = fff0b0` and
/// `text.title.letters = gilded` or `button.letters_focus = gilded`.
#[derive(Clone, Debug, PartialEq)]
pub struct Letters {
    pub name: String,
    /// Instead of the colour the box gives.
    pub ink: Option<Color>,
    /// Metal: from this colour at the top of a line to `ink` in the `middle`
    /// (0 to 1) and on to this one at the bottom.
    pub top: Option<Color>,
    pub bottom: Option<Color>,
    pub middle: f32,
    /// An edge inside them, so wide: this colour at the upper left and that one
    /// at the lower right. Dark and nothing: cut in. Light and dark: raised.
    pub bevel: f32,
    pub upper: Color,
    pub lower: Color,
    /// The rim of what they are cut into, outside at the lower right.
    pub lip: f32,
    pub lip_color: Color,
    /// A soft ground around them.
    pub halo: f32,
    pub halo_color: Color,
    /// Smaller text is plain.
    pub least: f32,
}

impl Default for Letters {
    fn default() -> Self {
        Letters {
            name: String::new(),
            ink: None,
            top: None,
            bottom: None,
            middle: 0.5,
            bevel: 0.0,
            upper: CLEAR,
            lower: CLEAR,
            lip: 0.0,
            lip_color: CLEAR,
            halo: 0.0,
            halo_color: CLEAR,
            least: 26.0,
        }
    }
}

/// Another picture over that of a frame, with the same edges.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub picture: String,
    pub tint: Color,
    /// It has the colour of the entry (`Node::paint`) instead, if that has one.
    pub paint: bool,
    /// It is light: added to what is there.
    pub light: bool,
    /// When it is there: empty: always, `focus`, `chosen`, `rest` (without the
    /// focus).
    pub when: String,
}

impl Default for Layer {
    fn default() -> Self {
        Layer { picture: String::new(), tint: WHITE, paint: false, light: false, when: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub fill: Color,
    /// At the lower edge.
    pub fill2: Color,
    /// Clear: the text has the colours of what the box lies on.
    pub ink: Color,
    /// Less important text.
    pub note: Color,
    pub line: f32,
    pub line_color: Color,
    /// Slanting stripes of this colour over the first one; clear: none.
    pub stripe: Color,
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
    /// Four different ones instead of `edge`: left, top, right, bottom.
    pub edges: Option<Sides>,
    /// Between them it is not stretched but keeps its size, along `x`, `y` or
    /// `both`: cut off if there is less room, repeated if there is more. Where
    /// it begins depends on the entry, so that neighbours do not look alike.
    pub repeat: String,
    /// Patterns that do not go on in themselves: over so many pixels one part
    /// passes over into the next. Not for what can be seen through.
    pub joint: f32,
    /// Another picture for boxes as large as a page, at least `wide_from` units wide and half as
    /// high: what is repeated on a small one without anybody seeing it is a pattern there. Between
    /// its edges it gets darker towards them, by `wide_dusk` (0 to 1). `wide_edge` and `wide_scale`:
    /// its own edges; 0: they are as those of the other picture.
    pub wide: String,
    pub wide_from: f32,
    pub wide_dusk: f32,
    pub wide_edge: f32,
    pub wide_scale: f32,
    /// There are so many of each picture, called `<name>.1`, `<name>.2` …;
    /// which one it is depends on the entry (in a list on its number).
    pub variants: f32,
    pub over: [Layer; 2],
    /// In the evening the pictures are multiplied with this, and the texts have
    /// these colours.
    pub evening: Option<Color>,
    pub ink_evening: Option<Color>,
    pub note_evening: Option<Color>,
    /// How names in it are made, see [`Letters`]; the same with the focus,
    /// chosen, and pressed (empty: as without).
    pub letters: String,
    pub letters_focus: String,
    pub letters_chosen: String,
    pub letters_down: String,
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

/// A lever or whatever else a skin has for switches.
#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    /// `frames` pictures side by side, from off to on. Empty: `Groove`, `Level`
    /// and `Knob` make one.
    pub picture: String,
    pub frames: f32,
    pub w: f32,
    pub h: f32,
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
    /// More boxes, for `Node::look`. In a file: `look.sign = button` begins as
    /// that plate, `look.sign.picture = …`.
    pub named: Vec<(String, Look)>,
    /// Ways to make letters, for `TextLook::letters` and `Look::letters`.
    pub letters: Vec<Letters>,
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
    /// A frame picture instead of the line, `ring_gap` around the focused
    /// thing: its edges in its own pixels, and units per pixel. A picture
    /// `<name>.seat` lies over it in the person's colour; without one it has
    /// that colour itself if there are several people.
    pub ring_picture: String,
    pub ring_edges: Option<Sides>,
    pub ring_scale: f32,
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
    pub switch: Switch,
    /// Size of what moves on a slider.
    pub knob_w: f32,
    pub knob_h: f32,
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
    /// The frame around a page has the same size and place on every one of them: the line with the name
    /// is as high without a note below it, and the help at the lower edge ([`crate::page::Page::told`])
    /// lies in the frame, not below it.
    pub same_frame: bool,
    /// The name of the program is painted behind the first page: it needs no words there.
    pub painted_name: bool,
    /// Dark or light button pictures.
    pub dark_hints: bool,
    /// Show the "confirm" button on the focused thing itself.
    pub confirm_badge: bool,
    /// Height of buttons and rows.
    pub target: f32,
    pub gap: f32,
    /// Of scroll bars.
    pub bar: f32,
    /// Long lists with columns and texts beside them show their bar also while there is nothing to scroll.
    pub bar_stays: bool,
    /// A choice with arrows has no sign for the list its name opens.
    pub quiet_lists: bool,
    /// Such a choice has no arrows at all: it is a field with its name and a sign at its end, and a press anywhere on it
    /// opens the list.
    pub drops: bool,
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
    /// `left top right bottom`, one number for all, or `none`.
    Edges(&'a mut Option<Sides>),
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
            stripe: CLEAR,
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
            edges: None,
            repeat: String::new(),
            joint: 0.0,
            wide: String::new(),
            wide_from: 640.0,
            wide_dusk: 0.0,
            wide_edge: 0.0,
            wide_scale: 0.0,
            variants: 0.0,
            over: [Layer::default(), Layer::default()],
            evening: None,
            ink_evening: None,
            note_evening: None,
            letters: String::new(),
            letters_focus: String::new(),
            letters_chosen: String::new(),
            letters_down: String::new(),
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
            wide: 0.58,
            outline: 0.0,
            outline_color: CLEAR,
            drop: 0.0,
            drop_color: CLEAR,
            even_digits: false,
            letters: String::new(),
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
        // (what is still being tried out looks the same everywhere: nobody shall take it for the rest)
        let yellow = [0xf6, 0xc2, 0x3e, 255];
        let tried = Look {
            fill: yellow,
            fill2: yellow,
            stripe: [0xe6, 0xa6, 0x1c, 255],
            ink: [0x26, 0x1a, 0x04, 255],
            note: [0x26, 0x1a, 0x04, 255],
            line: 2.0,
            line_color: [0xff, 0xe0, 0x8a, 255],
            radius: 4.0,
            pad_x: 16.0,
            pad_y: 5.0,
            ..look
        };
        let tried = [(TRIED, tried.clone()), (TRIED_BAND, Look { line: 0.0, radius: 2.0, pad_y: 1.0, ..tried })];
        // (on wood, stone and paper alike)
        let none = Look { fill: CLEAR, fill2: CLEAR, ink: CLEAR, note: CLEAR, shadow: 0.0, ..Look::default() };
        let thin: Color = [0x9a, 0x8a, 0x64, 0x60];
        let settings = [
            (SETTING, Look { pad_x: 8.0, pad_y: 5.0, ..none.clone() }),
            (SETTING_TRIED, Look { fill: [0xf6, 0xc2, 0x3e, 0x18], fill2: [0xf6, 0xc2, 0x3e, 0x18], pad_x: 8.0, pad_y: 5.0, radius: 0.0, ..none.clone() }),
            (THIN_LINE, Look { fill: thin, fill2: thin, radius: 0.0, pad_x: 0.0, pad_y: 0.0, ..none.clone() }),
            (CHIP, Look { line: 1.5, line_color: [0x9a, 0x8a, 0x64, 0xb0], radius: 4.0, pad_x: 8.0, pad_y: 1.0, ..none.clone() }),
            (FOUND, Look { fill: [0xf6, 0xc2, 0x3e, 0x50], fill2: [0xf6, 0xc2, 0x3e, 0x50], radius: 2.0, pad_x: 0.0, pad_y: 0.0, ..none }),
        ];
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
            named: tried.into_iter().chain(settings).map(|(name, l)| (name.into(), l)).collect(),
            letters: Vec::new(),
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
            ring_picture: String::new(),
            ring_edges: None,
            ring_scale: 1.0,
            lift: 0.0,
            seats: SEATS,
            seat_inks: std::array::from_fn(|i| ink_on(SEATS[i])),
            signs: "sign".into(),
            marker: Marker::default(),
            token: Token::default(),
            switch: Switch { picture: String::new(), frames: 2.0, w: 84.0, h: 44.0 },
            knob_w: 38.0,
            knob_h: 38.0,
            backdrop: String::new(),
            veil: CLEAR,
            go: "slide".into(),
            panels: true,
            same_frame: false,
            painted_name: false,
            page_width: 1500.0,
            dark_hints: true,
            confirm_badge: false,
            target: 64.0,
            gap: 14.0,
            bar: 12.0,
            bar_stays: false,
            quiet_lists: false,
            drops: false,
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

/// The looks of the button for what is experimental while that is shown, and of the band over it.
pub const TRIED: &str = "tried";
pub const TRIED_BAND: &str = "tried-band";

/// Those of a list of settings: a line, one of what is experimental, what parts them, the place of what was looked for, and
/// the letters it was found by.
pub const SETTING: &str = "setting";
pub const SETTING_TRIED: &str = "setting-tried";
pub const THIN_LINE: &str = "thin-line";
pub const CHIP: &str = "chip";
pub const FOUND: &str = "found";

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

/// How well this ink can be read on a picture: on its darkest and on its
/// lightest tenth, whichever is worse. `rim`: pixels at the edges where nothing
/// is written. For the tests of a skin: 4.5 is enough for small text, 3 for
/// letters from 32 units on.
pub fn legible(ink: Color, on: &Image, rim: Sides) -> f32 {
    let (x0, x1) = (rim.left as u32, on.w.saturating_sub(rim.right as u32));
    let (y0, y1) = (rim.top as u32, on.h.saturating_sub(rim.bottom as u32));
    let mut all: Vec<Color> = (y0..y1).flat_map(|y| (x0..x1).map(move |x| ((y * on.w + x) * 4) as usize)).filter_map(|i| on.rgba.get(i..i + 4)?.try_into().ok()).collect();
    all.retain(|c| c[3] > 200);
    all.sort_by_key(|c| c[0] as u32 * 2126 + c[1] as u32 * 7152 + c[2] as u32 * 722);
    let tenth = all.len().div_ceil(10);
    let mean = |some: &[Color]| std::array::from_fn(|i| if i == 3 { 255 } else { (some.iter().map(|c| c[i] as u32).sum::<u32>() / some.len().max(1) as u32) as u8 });
    contrast(ink, mean(&all[..tenth])).min(contrast(ink, mean(&all[all.len() - tenth..])))
}

impl Look {
    fn fields(&mut self, g: &mut dyn FnMut(&str, Field)) {
        use Field as F;
        g("fill", F::Color(&mut self.fill));
        g("fill2", F::Color(&mut self.fill2));
        g("ink", F::Color(&mut self.ink));
        g("note", F::Color(&mut self.note));
        g("line", F::Num(&mut self.line));
        g("line_color", F::Color(&mut self.line_color));
        g("stripe", F::Color(&mut self.stripe));
        g("radius", F::Num(&mut self.radius));
        g("depth", F::Num(&mut self.depth));
        g("depth_color", F::Color(&mut self.depth_color));
        g("shadow", F::Num(&mut self.shadow));
        g("shadow_color", F::Color(&mut self.shadow_color));
        g("soft", F::Num(&mut self.soft));
        g("billow", F::Num(&mut self.billow));
        g("pad_x", F::Num(&mut self.pad_x));
        g("pad_y", F::Num(&mut self.pad_y));
        g("picture", F::Word(&mut self.picture));
        g("picture_focus", F::Word(&mut self.picture_focus));
        g("picture_chosen", F::Word(&mut self.picture_chosen));
        g("picture_down", F::Word(&mut self.picture_down));
        g("edge", F::Num(&mut self.edge));
        g("edge_scale", F::Num(&mut self.edge_scale));
        g("edges", F::Edges(&mut self.edges));
        g("repeat", F::Word(&mut self.repeat));
        g("joint", F::Num(&mut self.joint));
        g("wide", F::Word(&mut self.wide));
        g("wide_from", F::Num(&mut self.wide_from));
        g("wide_dusk", F::Num(&mut self.wide_dusk));
        g("wide_edge", F::Num(&mut self.wide_edge));
        g("wide_scale", F::Num(&mut self.wide_scale));
        g("variants", F::Num(&mut self.variants));
        for (n, l) in self.over.iter_mut().enumerate() {
            let n = n + 1;
            g(&format!("over{n}"), F::Word(&mut l.picture));
            g(&format!("over{n}_tint"), F::Color(&mut l.tint));
            g(&format!("over{n}_paint"), F::Flag(&mut l.paint));
            g(&format!("over{n}_light"), F::Flag(&mut l.light));
            g(&format!("over{n}_when"), F::Word(&mut l.when));
        }
        g("evening", F::Maybe(&mut self.evening));
        g("ink_evening", F::Maybe(&mut self.ink_evening));
        g("note_evening", F::Maybe(&mut self.note_evening));
        g("letters", F::Word(&mut self.letters));
        g("letters_focus", F::Word(&mut self.letters_focus));
        g("letters_chosen", F::Word(&mut self.letters_chosen));
        g("letters_down", F::Word(&mut self.letters_down));
    }
}

/// The sizes and the air of every page, for looks that differ only in what they are made of: read
/// this first, and then the own file.
pub const MEASURES: &str = include_str!("measures.theme");

impl Theme {
    pub fn look(&self, s: Plate) -> &Look {
        &self.looks[s as usize]
    }

    /// The box a node stands in, if it has one.
    pub fn box_of(&self, n: &Node) -> Option<&Look> {
        let named = n.look.as_ref().and_then(|name| self.named.iter().find(|l| *l.0 == **name));
        named.map(|l| &l.1).or_else(|| n.plate.map(|p| self.look(p)))
    }

    /// The number of a way to make letters.
    pub fn letters_named(&self, name: &str) -> Option<usize> {
        if name.is_empty() { None } else { self.letters.iter().position(|l| l.name == name) }
    }

    /// Every value with its name in the file.
    pub fn fields(&mut self, f: &mut dyn FnMut(&str, Field)) {
        self.fields_about("", f);
    }

    /// Of the looks, texts and letters, of which there are hundreds, only those that `key` can name:
    /// a file has hundreds of lines, too. (Empty: all.)
    fn fields_about(&mut self, key: &str, f: &mut dyn FnMut(&str, Field)) {
        use Field as F;
        let about = |group: &str, name: &str| {
            let rest = key.strip_prefix(group).and_then(|k| k.strip_prefix(name));
            key.is_empty() || rest.is_some_and(|r| r.starts_with('.'))
        };
        f("name", F::Word(&mut self.name));
        for (role, n) in ROLES.into_iter().filter(|r| about("text.", r.1)) {
            let t = &mut self.texts[role as usize];
            let mut g = |k: &str, v: Field| f(&format!("text.{n}.{k}"), v);
            g("fonts", F::Word(&mut t.fonts));
            g("strong", F::Word(&mut t.strong));
            g("size", F::Num(&mut t.size));
            g("min", F::Num(&mut t.min));
            g("line", F::Num(&mut t.line));
            g("wide", F::Num(&mut t.wide));
            g("gap", F::Num(&mut t.gap));
            g("outline", F::Num(&mut t.outline));
            g("outline_color", F::Color(&mut t.outline_color));
            g("drop", F::Num(&mut t.drop));
            g("drop_color", F::Color(&mut t.drop_color));
            g("even_digits", F::Flag(&mut t.even_digits));
            g("letters", F::Word(&mut t.letters));
        }
        for l in self.letters.iter_mut().filter(|l| about("letters.", &l.name)) {
            let name = l.name.clone();
            let mut g = |k: &str, v: Field| f(&format!("letters.{name}.{k}"), v);
            g("ink", F::Maybe(&mut l.ink));
            g("top", F::Maybe(&mut l.top));
            g("bottom", F::Maybe(&mut l.bottom));
            g("middle", F::Num(&mut l.middle));
            g("bevel", F::Num(&mut l.bevel));
            g("upper", F::Color(&mut l.upper));
            g("lower", F::Color(&mut l.lower));
            g("lip", F::Num(&mut l.lip));
            g("lip_color", F::Color(&mut l.lip_color));
            g("halo", F::Num(&mut l.halo));
            g("halo_color", F::Color(&mut l.halo_color));
            g("least", F::Num(&mut l.least));
        }
        for (plate, n) in PLATES.into_iter().filter(|p| about("", p.1)) {
            self.looks[plate as usize].fields(&mut |k, v| f(&format!("{n}.{k}"), v));
        }
        for (n, l) in self.named.iter_mut().filter(|l| about("look.", &l.0)) {
            l.fields(&mut |k, v| f(&format!("look.{n}.{k}"), v));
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
        f("ring_picture", F::Word(&mut self.ring_picture));
        f("ring_edges", F::Edges(&mut self.ring_edges));
        f("ring_scale", F::Num(&mut self.ring_scale));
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
        f("switch.picture", F::Word(&mut self.switch.picture));
        f("switch.frames", F::Num(&mut self.switch.frames));
        f("switch.w", F::Num(&mut self.switch.w));
        f("switch.h", F::Num(&mut self.switch.h));
        f("knob_w", F::Num(&mut self.knob_w));
        f("knob_h", F::Num(&mut self.knob_h));
        f("signs", F::Word(&mut self.signs));
        f("backdrop", F::Word(&mut self.backdrop));
        f("veil", F::Color(&mut self.veil));
        f("go", F::Word(&mut self.go));
        f("panels", F::Flag(&mut self.panels));
        f("same_frame", F::Flag(&mut self.same_frame));
        f("painted_name", F::Flag(&mut self.painted_name));
        f("bar_stays", F::Flag(&mut self.bar_stays));
        f("quiet_lists", F::Flag(&mut self.quiet_lists));
        f("drops", F::Flag(&mut self.drops));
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

    /// What has a name of its own is there from the first line about it.
    fn begin(&mut self, key: &str, value: &str) -> Result<bool, String> {
        if let Some(k) = key.strip_prefix("look.") {
            let plate = PLATES.iter().find(|p| p.1 == value);
            let (name, whole) = match (plate, k.rsplit_once('.')) {
                (Some(_), _) => (k, true),
                (None, Some((name, _))) => (name, false),
                (None, None) => return Err(format!("no such plate: {value}")),
            };
            let look = match plate {
                Some(p) => self.look(p.0).clone(),
                None => Look { fill: CLEAR, fill2: CLEAR, pad_x: 0.0, pad_y: 0.0, ..Look::default() },
            };
            match self.named.iter_mut().find(|l| l.0 == name) {
                Some(l) if whole => l.1 = look,
                Some(_) => {}
                None => self.named.push((name.into(), look)),
            }
            return Ok(whole);
        }
        if let Some((name, _)) = key.strip_prefix("letters.").and_then(|k| k.rsplit_once('.'))
            && self.letters_named(name).is_none()
        {
            self.letters.push(Letters { name: name.into(), ..Letters::default() });
        }
        Ok(false)
    }

    fn set(&mut self, key: &str, value: &str) -> Result<(), String> {
        if self.begin(key, value)? {
            return Ok(());
        }
        let mut found = Err(format!("no such value: {key}"));
        let second = key.strip_suffix(".fill").map(|k| format!("{k}.fill2"));
        self.fields_about(key, &mut |k, field| {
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
                Field::Edges(v) if value == "none" => {
                    *v = None;
                    Some(())
                }
                Field::Edges(v) => {
                    let n: Vec<f32> = value.split_whitespace().map_while(|x| x.parse().ok()).filter(|x| (0.0..1e4).contains(x)).collect();
                    match n[..] {
                        [all] => Some(Sides::all(all)),
                        [left, top, right, bottom] => Some(Sides { left, top, right, bottom }),
                        _ => None,
                    }
                    .map(|x| *v = Some(x))
                }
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
                Field::Edges(v) => v.map_or("none".into(), |s| format!("{} {} {} {}", s.left, s.top, s.right, s.bottom)),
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
        t.read("look.sign.board = button\nlook.sign.board.picture = plank # of oak\nlook.sign.board.edges = 40 12 41 60\nletters.cut.bevel = 2").unwrap();
        t.read("look.chain.repeat = y\ntext.title.letters = cut\nbutton.over2_paint = true").unwrap();
        let named = |name: &str| t.named.iter().find(|l| l.0 == name).unwrap().1.clone();
        assert_eq!((named("sign.board").fill, named("chain").fill), (t.look(Plate::Button).fill, CLEAR));
        assert_eq!(named("sign.board").edges, Some(Sides { left: 40.0, top: 12.0, right: 41.0, bottom: 60.0 }));
        assert_eq!(t.letters_named(&t.texts[0].letters), Some(0));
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
        assert!(t.read("look.x = nothing").is_err() && t.read("button.edges = 1 2").is_err() && t.read("letters.x.y = 1").is_err());
    }

    #[test]
    fn a_text_on_a_picture_is_as_good_as_on_its_worst_tenth() {
        // brown wood, a tenth of it nearly black, with a black rim
        let of = |x: u32, y: u32| if x == 0 || y == 0 { [0, 0, 0, 255] } else if x <= 2 { [30, 20, 10, 255] } else { [200, 150, 90, 255] };
        let wood = Image { w: 21, h: 11, rgba: (0..11).flat_map(|y| (0..21).flat_map(move |x| of(x, y))).collect() };
        let (ink, rim) = ([20, 10, 0, 255], Sides { left: 1.0, top: 1.0, ..Sides::default() });
        assert!(contrast(ink, [200, 150, 90, 255]) > 7.0 && legible(ink, &wood, rim) < 1.5);
        assert!(legible(ink, &wood, Sides { left: 3.0, ..rim }) > 7.0);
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
