//! The toolkit for everything outside a match: menus, campaigns, lobby,
//! settings. Made for controllers, fingers and mice at the same time, for up
//! to twelve people at one screen, from a handheld to a television.
//!
//! It knows no graphics card and no game. The application gives content and
//! input; it gets events and a list of things to draw:
//!
//! ```
//! use std::rc::Rc;
//! use wusel_ui::{node::id, page::*, screen::Screen, skin::Plain, text::Fonts, ui::{Ui, What}};
//!
//! // 1. what a page offers, without a word about looks
//! fn start(ranked: bool) -> Page {
//!     let play = Item { rank: Rank::Main, first: true, help: "Alone or together".into(), ..Item::new("play", "Play") };
//!     let rank = Item { locked: !ranked, ..Item::new("ranked", "Ranked") };
//!     Page::new("start", "start", "Wusel Engine")
//!         .with("main", Body::Items(Items::new("areas", vec![play, rank])))
//!         .with("help", Body::Explain(2))
//! }
//!
//! // 2. once: a skin, fonts, a screen
//! let skin = Plain::read("name = plain\nbutton.fill = 203040", Vec::new()).unwrap();
//! let mut ui = Ui::new(Rc::new(skin), Fonts::default(), Screen::new(1920.0, 1080.0));
//! ui.open(start(false));
//!
//! // 3. every frame (`ui.run(&mut input, now)` asks the devices as well)
//! let now = 0.016;
//! for e in ui.tick(now) {
//!     match e.what {
//!         What::Press if e.id == id("play") => ui.open(Page::new("free", "people", "Free play").back("Back")),
//!         What::Back => _ = ui.back(),
//!         _ => {}
//!     }
//! }
//! ui.set("start", start(true)); // the content has changed
//! let frame = ui.paint(now);    // `frame.list` for `render::Renderer`
//! assert!(frame.changed);
//! ```
//!
//! # Parts
//!
//! | Module | |
//! |---|---|
//! | [`page`] | What a page offers. Written once, for all skins |
//! | [`skin`] | How pages are arranged and move; the usual arrangement of every page |
//! | [`theme`] | Colours, sizes, fonts, frames, sounds, as a struct and a text file |
//! | [`scene`] | A page that is a picture, with places on it; a text file as well |
//! | [`files`] | Large pictures, read when a page shows them |
//! | [`party`] | Everybody at this screen and elsewhere, as one area of a page |
//! | [`node`] | The widgets, for skins and pages of their own kind |
//! | [`ui`] | Pages on top of each other, focus of everybody, input, events |
//! | [`draw`], [`render`] | The list of things to draw, and wgpu drawing it |
//! | [`tree`], [`text`], [`focus`], [`scroll`], [`paint`], [`board`] | The inside: places, lines of text, ways of the focus, windows, looks, keyboard |
//!
//! # A new skin
//!
//! One file is enough: a theme, read with [`skin::Plain::read`]. It has to
//! define nothing; what it leaves out stays as in `Theme::default()`.
//!
//! A module that implements [`skin::Skin`] can do more. It *has to* give
//! `theme()`. It *can* give
//!
//! * `arrange`: its own arrangement for a kind of page. `None` means the usual
//!   one, so a page nobody thought of still works. Everything is found by the
//!   ids of the content; events stay the same. `skin::part`, `heading`,
//!   `item_button`, `item_lines`, `pick`, `entry`, `people`, `hints` make the
//!   pieces, `node::places` puts things anywhere on a picture or a live map,
//! * `backdrop`: a picture behind a page, or `Live`: the program draws there
//!   (a look with pictures behind all pages can have the running match in a
//!   frame on one of them, `node::live`),
//! * `go` and `motion`: how one page follows another. For flights of a camera
//!   the program reads `Ui::flight`,
//! * `fonts` and `pictures`: files and images by the names the theme uses. A
//!   frame called `slip` may have `slip.focus`, `slip.chosen`, `slip.down`,
//! * `files`: large pictures as WebP files. They are read in a thread, only
//!   as fine as the window shows them, and freed when no page has them. With
//!   a `hall.tiny`, a few dozen pixels wide, there is something of `hall` at
//!   once; else the picture before stays until it is read. Frames of a theme,
//!   signs and everything on a scene may be files, too. The backdrop of the
//!   first page is read before there is a window, and so is what `first` names.
//!
//! A page as a picture, with a board at each house, is a [`scene::Scene`]:
//!
//! ```
//! use std::rc::Rc;
//! use wusel_ui::{node::Node, page::Page, scene::Scene, screen::Room, skin::{self, Backdrop, Skin}, theme::Theme};
//!
//! struct Village(Theme, Rc<Scene>);
//!
//! impl Skin for Village {
//!     fn theme(&self) -> &Theme {
//!         &self.0
//!     }
//!     // what is behind it: pages in the same scene keep it
//!     fn backdrop(&self, _: &Page) -> Backdrop {
//!         Backdrop::Scene(self.1.clone())
//!     }
//!     // what stands on it; `None` if no layout suits the window: the usual
//!     // arrangement comes, over the same picture
//!     fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
//!         match &*page.kind {
//!             "start" => skin::scene(&self.1, page, room, &self.0, |item| skin::item_button(item, room)),
//!             _ => None,
//!         }
//!     }
//! }
//! ```
//!
//! The scene says where boards stand, what lights up at which entry, what
//! moves, where each direction leads and the roads a marker (`Theme::marker`,
//! a settler or a lantern) walks. `Ui::hour` is the hour of the day: a scene
//! with a second picture gets dark. `Scene::check` finds mistakes.
//! `--example scene -- village.scene <pictures> <out>` draws it with all its
//! places, areas and ways. `Skin::alive` draws what lives on it; `List::place`
//! and `List::focus` tell where the entries are, `List::hour` how late it is.
//!
//! ## Boxes of pictures and letters of metal
//!
//! All of it is in the theme file; `examples/looks.rs` makes planks, stones,
//! chains and a lever this way and draws them (`--example looks -- out.png`).
//!
//! ```text
//! button.picture = plank          # plank.1, plank.2, plank.3: by the entry
//! button.variants = 3
//! button.edges = 40 14 40 14      # left top right bottom, not stretched
//! button.repeat = x               # the middle is cut or repeated: x, y, both
//! button.joint = 24               # over so many pixels its parts pass over into each other
//! button.picture_focus = plank.lit
//! button.over1 = rim              # up to two more pictures over it
//! button.over1_paint = true       # in the colour of the entry (Node::paint)
//! button.over1_when = focus       # or chosen, rest; empty: always
//! button.over2 = glow
//! button.over2_light = true       # added to what is below, also at night
//! button.evening = 8a7fa8         # multiplied when it gets dark (Ui::hour)
//! button.ink_evening = fff0d8
//! button.letters = cut            # letters_focus, letters_chosen, letters_down
//! focus.ink = none                # the box keeps its own ink with the focus
//! quiet.ink = 00000000            # its text has the colours of what it lies on
//!
//! look.stone = button             # a look of your own: Node::look("stone")
//! look.stone.picture = stone
//!
//! letters.cut.bevel = 1.6         # its upper edge dark, a light lip below
//! letters.cut.upper = 0d0602d0
//! letters.cut.lip = 1.4
//! letters.cut.lip_color = ffe6b8a0
//! letters.gilded.top = fff4bd     # from top over ink to bottom
//! letters.gilded.ink = e2a527
//! letters.gilded.bottom = 8a5410
//! letters.gilded.halo = 7         # a soft ground around them
//! letters.gilded.halo_color = 1c0d02b0
//! text.title.letters = gilded     # every title; notes and stories stay plain
//!
//! ring_picture = ring             # the focus as a picture instead of a line
//! switch.picture = lever          # a strip of pictures from off to on
//! switch.frames = 5
//! ```
//!
//! For nodes there are [`Node::part`](node::Node::part) (a cell of a sheet),
//! `stages` (a picture that follows the entry it is in), `hangs` and `lies`
//! (chains, ropes and signs that need no room). [`theme::legible`] is the
//! contrast of an ink on a picture: a skin's test asks for 4.5 where text is
//! small.
//!
//! ## Everybody who plays together
//!
//! A page may have a [`page::Body::Party`]: up to twelve people at this screen
//! and any number of other machines. [`party::arrange`] draws it as one button
//! of a fixed size with the figures and tents of a [`party::Kit`]; it never
//! grows. A scene takes its pieces ([`party::places`], [`party::afar`],
//! [`party::one`]) through [`skin::scene_with`]. With several people everybody
//! has a small token at what they are on (`token.…` in the theme).
//!
//! `Ui::wear` puts on another skin at any time; pages, focus, typed text and
//! places in lists stay.
//!
//! # Rules
//!
//! * Sizes are units: pixels of a screen 1080 high. Text never gets smaller
//!   than its minimum; it wraps, then shrinks, then its window scrolls.
//! * Nothing is reached by one kind of device alone.
//! * What moves by itself does so [`scene::PICTURES`] times a second at most,
//!   and not at all with `Ui::calm`. A program that draws only when it has to
//!   asks `Ui::due`.
//! * `Ui::problems` finds cut and covered texts, `Ui::unreachable` what a
//!   stick cannot reach. New pages and skins belong into such a test for all
//!   languages and sizes; see `tests/pages.rs`.
#![forbid(unsafe_code)]

pub mod art;
pub mod board;
pub mod draw;
pub mod files;
pub mod focus;
pub mod geom;
pub mod letters;
pub mod node;
pub mod packed;
pub mod page;
pub mod paint;
pub mod parts;
pub mod party;
pub mod pixels;
pub mod points;
#[cfg(feature = "gpu")]
pub mod render;
pub mod scene;
pub mod screen;
pub mod scroll;
pub mod skin;
pub mod text;
pub mod theme;
pub mod tree;
pub mod ui;
