// SPDX-License-Identifier: GPL-3.0-or-later

//! What a client lets people choose, apart from the rules, and the values of
//! the three presets.

pub use crate::aid::Military;
pub use wusel_input::alike::Layout;
pub use wusel_input::defaults::PadStyle;
pub use wusel_players::Show as Numbers;
pub use wusel_ui_s2::words::Language;
use wusel_formats_s2::content::Nation;
use wusel_looks::guise::Guise;
pub use wusel_looks::wardrobe::Style;
use wusel_looks::wardrobe::Choice;
use wusel_view_s2::look::Group;
use std::sync::Arc;

/// When the places are marked where something can be built. The key and the button for it always
/// work; this is what holds until they are used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Places {
    /// As in the original.
    #[default]
    Off,
    /// With a finger: there is no pointer that would show what fits below it.
    Touch,
    Always,
}

/// What moves while the right mouse button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// The view, as in the original: the mouse goes right, so does the view.
    View,
    /// The land follows the mouse, as fingers do it.
    Land,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Conveniences of the windows.
    pub ui: wusel_ui_s2::Options,
    pub language: Language,
    /// Pixels of the screen for one of the interface; nothing: what fits.
    pub ui_scale: Option<u32>,
    /// In percent of that, the next whole number there is room for; the land stays as it is.
    pub panel_size: u32,
    /// The stone border around large views.
    pub border: bool,

    /// The pictures of each group, in the order of [`Group::ALL`].
    pub styles: [Style; Group::ALL.len()],
    /// Who shows each nation, in the order of its numbers, whatever the styles say about its
    /// houses, people and goods. `None`: whoever fits it in the pictures that they name.
    pub guises: [Option<Guise>; 4],
    /// The same for the people of Settlers I.
    pub first: Option<Guise>,
    /// Catapults look a little different for each nation, from the beginning of a match on.
    pub national_catapults: bool,
    /// Enlarged pictures without visible pixels.
    pub smooth: bool,
    /// The land in 3D, seen from wherever one likes ([`crate::solid`]).
    pub solid: bool,
    /// Day and night follow each other there.
    pub days: bool,
    /// How much sharper the land is drawn, in percent.
    pub sharpen: i32,
    /// The land fades out where nobody has been, instead of ending there.
    pub soft_fog: bool,

    /// The smallest and largest size of the land, times that of the
    /// interface. The original knows 1 and 2. With [`Self::free_zoom`] small maps are seen as a
    /// whole, see [`wusel_gpu::farthest`].
    pub zoom: (f32, f32),
    /// Mouse wheel, stick and fingers zoom; otherwise only the original's
    /// switch between small and large.
    pub free_zoom: bool,
    /// The mouse wheel zooms towards the pointer, not from the middle of the picture.
    pub zoom_to_pointer: bool,
    pub drag: Drag,
    /// No pointer is seen while the mouse drags the map.
    pub hide_dragging: bool,
    /// The view moves while the pointer is at the edge of the view.
    pub edge_scroll: bool,
    /// Pixels of the interface per second for keys, sticks and the edge.
    pub scroll_speed: f32,

    /// The right mouse button, a controller's second button and a held finger
    /// begin a road at an own flag and set a flag elsewhere, without a window.
    pub quick_orders: bool,
    /// While a road is built, the way to the pointer is shown.
    pub road_preview: bool,
    /// Where something can be built.
    pub places: Places,
    /// Where military buildings can stand and what can be attacked.
    pub military_aid: Military,
    /// Everybody's number on the small map and above military buildings.
    pub numbers: Numbers,
    /// Pictures of the buttons in use at the lower edge.
    pub button_hints: bool,
    /// Says why an order was refused. The original only ignores it.
    pub explain_refusals: bool,
    /// The match waits while somebody who plays alone reads a new page of a
    /// mission.
    pub pause_to_read: bool,
    /// Controllers shake a little.
    pub rumble: bool,
    /// How a controller works.
    pub pad: PadStyle,
    /// Which keys everybody begins with.
    pub keys: Layout,
    /// What the help for the keyboard says if they are not those of the original.
    pub key_help: Option<Arc<str>>,
    /// Windows one at a time and as large as the view allows, for people far
    /// from the screen. Nothing: with several views, small ones, and for
    /// whoever uses a controller or a finger.
    pub couch: Option<bool>,
}

impl Options {
    /// As the original.
    pub fn vanilla() -> Self {
        Self {
            ui: wusel_ui_s2::Options::vanilla(),
            language: Language::English,
            ui_scale: None,
            panel_size: 100,
            border: true,
            styles: [Style::Original; Group::ALL.len()],
            guises: [None; 4],
            first: None,
            national_catapults: false,
            smooth: false,
            solid: false,
            days: false,
            sharpen: 0,
            soft_fog: false,
            zoom: (1.0, 2.0),
            free_zoom: false,
            zoom_to_pointer: false,
            drag: Drag::View,
            hide_dragging: false,
            edge_scroll: false,
            scroll_speed: 600.0,
            quick_orders: false,
            road_preview: false,
            places: Places::Off,
            military_aid: Military::Off,
            numbers: Numbers::Never,
            button_hints: false,
            explain_refusals: false,
            pause_to_read: true,
            rumble: false,
            pad: PadStyle::Mouse,
            keys: Layout::default(),
            key_help: None,
            couch: None,
        }
    }

    /// The original with what is only easier to use.
    pub fn vanilla_plus() -> Self {
        Self {
            ui: wusel_ui_s2::Options::plus(),
            zoom: (0.25, 3.0),
            free_zoom: true,
            quick_orders: true,
            places: Places::Touch,
            numbers: Numbers::Alike,
            button_hints: true,
            explain_refusals: true,
            rumble: true,
            pad: PadStyle::Strategy,
            keys: Layout { same: true, wasd: false },
            ..Self::vanilla()
        }
    }

    pub fn recommended() -> Self {
        Self {
            edge_scroll: true,
            road_preview: true,
            soft_fog: true,
            national_catapults: true,
            zoom: (0.25, 4.0),
            ..Self::vanilla_plus()
        }
    }

    /// All pictures in one style.
    pub fn with_style(self, style: Style) -> Self {
        Self { styles: [style; Group::ALL.len()], ..self }
    }

    /// `first`: in a match of Settlers I, all of whose people are of one nation.
    pub(crate) fn looks(&self, first: bool) -> Choice {
        let choice = |n: Nation| if first { self.first } else { self.guises[n as usize] };
        let guises = Nation::ALL.into_iter().filter_map(|n| Some((n.into(), choice(n)?))).collect();
        Choice { styles: self.styles, guises }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::recommended()
    }
}
