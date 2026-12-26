//! Everything about input that is not drawing: devices, players, actions,
//! button pictures. For all games and every screen.
//!
//! ```
//! use wusel_input::{action::*, bindings::Bindings, defaults::*, devices::Devices, feel::Rect, input::*};
//!
//! let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
//! // the game: `Devices::open(Options::default())`, and `window_event` for each of winit's
//! let mut input = Input::new(Devices::simulated(), bindings, false);
//! let view = View {
//!     rect: Rect::new(0.0, 0.0, 1920.0, 1080.0),
//!     contexts: vec![Context::Match, Context::Global],
//!     targets: vec![],
//! };
//! // once per frame
//! for (seat, out) in input.update(0.016, &[view]) {
//!     match out {
//!         Out::Act(act) => println!("player {}: {:?} {:?}", seat + 1, act.action, act.phase),
//!         Out::Pointer { x, y, .. } => println!("pointer at {x}, {y}"),
//!         _ => {}
//!     }
//! }
//! let _map_moves = input.scroll(0);
//! ```
//!
//! # The parts
//!
//! | Module | |
//! |---|---|
//! | [`devices`] | one list of events from all devices; each keeps its number when it is unplugged and returns |
//! | [`kind`] | which controller it is |
//! | [`seat`] | which player a device belongs to; joining, leaving, coming back |
//! | [`action`], [`chord`], [`defaults`], [`bindings`] | what can be done, and with which keys and buttons |
//! | [`alike`] | the same keys in all games, and what they are called there |
//! | [`controls`] | the player's changes as a text file |
//! | [`mapper`], [`touch`] | from events and fingers to actions |
//! | [`entry`] | text from the keyboard on the screen of a phone |
//! | [`feel`] | dead zones, pointer, round menus, repetition, rumble |
//! | [`hints`], [`icon`], [`draw`] | which button pictures to show, and the pictures |
//! | [`cover`] | what is done on something small that lies over a view while the match goes on |
//! | [`ring`] | the ring of orders for fingers and controllers, and the ways of units on the ground |
//! | [`input`] | all of it together, once per frame |
//!
//! # How each system is read, and why
//!
//! **Controllers: gilrs**, on Linux, Windows and macOS. It is maintained, was
//! in use already and has no limit on the number.
//!
//! - *Linux* reads evdev. Every logged-in user may read controllers there.
//! - *Windows* uses `Windows.Gaming.Input`, not XInput: that one ends at four
//!   controllers. Raw HID would need a table of report formats per model, and
//!   more code than the rest of this crate. The price: Windows tells only the
//!   window in front about controllers, and gives most of them no serial
//!   number.
//! - *macOS* reads IOKit's HID manager. gilrs has no rumble there.
//! - gilrs may give the number of a lost controller to another one of the same
//!   model. The identity is therefore our own: vendor, product and, where the
//!   system has it, serial number or socket.
//! - Steam hides the real controllers behind virtual ones and says so in two
//!   environment variables; those are obeyed, or every controller would play
//!   twice.
//!
//! **Android** has controllers only in the app's input queue, which gilrs does
//! not read and of which winit passes on neither sticks nor devices. So this
//! crate empties the queue itself (`Devices::android_events`), touch and
//! keyboard included. Names, ids and "unplugged" exist only in Java: the app
//! supplies a function that asks `InputDevice`.
//!
//! **Several mice**, each with a pointer of its own
//! ([`Devices::set_several_mice`](devices::Devices::set_several_mice)):
//!
//! - *Windows*: raw input names the mouse of every event, and winit passes it
//!   on (`Devices::device_event`).
//! - *X11*: XInput 2 names it too, without any permission. winit asks only
//!   for the common pointer, so a second connection listens to raw events.
//!   evdev would need a permission there that nobody has by default.
//! - *Wayland* never says which mouse it was. What remains is reading
//!   `/dev/input/event*`, which most systems allow only to the group `input`.
//!   [`SeveralMice::NeedsPermission`](devices::SeveralMice) says so; nothing is
//!   changed or asked for here. Such mice have no pointer acceleration.
//! - *macOS*: possible only through the HID manager with the permission for
//!   "Input Monitoring", which looks like a key logger to the player. Not
//!   offered. *Android* has one pointer for all mice.
//!
//! Devices are only listened to, never grabbed, and without the window's
//! focus nothing is reported.
//!
//! # Limits
//!
//! - All keyboards together are one device.
//! - Back paddles, touchpads and motion sensors of controllers are not read.
//! - One half of a Joy-Con pair, held sideways, has its own pictures, but its
//!   stick is not turned.
//! - Escape ends listening for a new key, so it can only be bound in the file.
//!
//! # What has been tried
//!
//! - Simulated devices: everything from [`devices`] to [`input`], with 12
//!   controllers and 4 mice at once.
//! - X11: a computer's five pointing devices are found one by one; motion,
//!   clicks and hot-plugging of two pointers on a test server.
//! - `/dev/input`: with files made for the test, not with a real mouse.
//! - Windows: the tests and the search for controllers run under Wine; raw
//!   mice and real controllers do not.
//! - macOS and Android: **only compiled, never run.**
//! - **No real controller has been connected yet**, on any system, so gilrs'
//!   side of [`devices`] and rumble are untested.

#![forbid(unsafe_code)]

/// The names of all actions, by language (`Action::text_key`).
pub const TEXTS: [(&str, &str); 7] = [
    ("en", include_str!("../i18n/en.ftl")),
    ("de", include_str!("../i18n/de.ftl")),
    ("es", include_str!("../i18n/es.ftl")),
    ("fr", include_str!("../i18n/fr.ftl")),
    ("ru", include_str!("../i18n/ru.ftl")),
    ("zh-Hans", include_str!("../i18n/zh-Hans.ftl")),
    ("pl", include_str!("../i18n/pl.ftl")),
];

pub mod action;
pub mod alike;
pub mod bindings;
pub mod chord;
pub mod controls;
pub mod cover;
pub mod defaults;
pub mod device;
pub mod devices;
pub mod draw;
pub mod entry;
pub mod feel;
pub mod hints;
pub mod icon;
pub mod input;
pub mod key;
pub mod kind;
pub mod lookup;
pub mod mapper;
pub mod ring;
pub mod seat;
pub mod speed;
mod sys;
pub mod touch;
#[cfg(feature = "winit")]
pub mod window;
