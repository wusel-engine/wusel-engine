// SPDX-License-Identifier: GPL-3.0-or-later

//! What a client lets people choose, apart from the rules, and the values of
//! the three presets.

pub use wusel_input::alike::Layout;
pub use wusel_input::defaults::PadStyle;
pub use wusel_players::Show as Numbers;
pub use wusel_ui_s3::words::Language;
use wusel_players::{ranges::Show as Rings, signs::Which, sites::Palette};
use wusel_view_s3::look::Group;

/// Whose pictures are drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    SettlersThree,
    /// Needs the files of Settlers IV; without them, or where it has nothing that fits, the
    /// pictures of Settlers III are shown.
    SettlersFour,
}

/// What moves while the right mouse button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// The view: the mouse goes right, so does the view.
    View,
    /// The land follows the mouse, as fingers do it.
    Land,
}

/// What shows where the chosen building can stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sites {
    /// A dot on every place, its colour says how uneven the ground is.
    Dots,
    /// Also dark houses on good places some fields apart, and a bright one under the pointer where
    /// it fits.
    Both,
    Houses,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Conveniences of the panel and its pages.
    pub ui: wusel_ui_s3::Options,
    pub language: Language,
    /// The pictures of each group, in the order of [`Group::ALL`]. A player who has chosen a
    /// guise ([`crate::Who::guise`]) wears that instead.
    pub styles: [Style; Group::ALL.len()],
    /// Pixels of the screen for one of the interface; nothing: what fits.
    pub ui_scale: Option<u32>,
    /// In percent of that, the nearest there is room for.
    pub panel_size: u32,

    /// The smallest and largest size of the land. The original knows only one.
    pub zoom: (f32, f32),
    /// Mouse wheel, stick and fingers zoom.
    pub free_zoom: bool,
    /// The mouse wheel zooms towards the pointer, not from the middle of the picture.
    pub zoom_to_pointer: bool,
    /// Enlarged pictures show no pixels.
    pub smooth: bool,
    pub drag: Drag,
    /// No pointer is seen while the mouse drags the map.
    pub hide_dragging: bool,
    /// The land in 3D instead of the flat picture, if the client has the models for it
    /// ([`crate::Table::set_solid`]).
    pub solid: bool,
    /// There it becomes evening and night, and morning again.
    pub days: bool,
    /// The view moves while the pointer is at the edge of the view. Players can
    /// switch it in the game's own settings, too.
    pub edge_scroll: bool,
    /// The slider in the game's own settings, 0 to 100.
    pub scroll_speed: u8,

    /// Keys the original does not have: select all soldiers, halt, back to the
    /// last place and others.
    pub more_keys: bool,
    /// What shows the places for the building that is chosen. The original has a setting for it.
    pub sites: Sites,
    /// The building under the pointer, and its work area, before it is placed.
    pub placement_preview: bool,
    /// Everybody's number on the small map and above military buildings.
    pub numbers: Numbers,
    /// Signs over the own houses that stand still or are served first.
    pub house_signs: Which,
    /// Rings around a chosen spell, towers and those who are selected.
    pub ranges: Rings,
    /// Dots of our own where a building can stand; nothing: those of the pictures.
    pub site_colors: Option<Palette>,
    /// Red rings on the small map where the player is attacked.
    pub attack_marks: bool,
    /// Pictures of the buttons in use at the lower edge.
    pub button_hints: bool,
    /// Says why an order was refused. The original only beeps, or does nothing.
    pub explain_refusals: bool,
    /// Controllers shake a little.
    pub rumble: bool,
    /// How a controller works.
    pub pad: PadStyle,
    /// A held finger, or a held button of a controller, opens a ring with the other orders for
    /// the selected units ([`wusel_input::ring`]).
    pub order_ring: bool,
    /// Where the selected units go, drawn on the ground.
    pub order_routes: bool,
    /// Which keys everybody begins with.
    pub keys: Layout,
    /// The whole view for the map and pages in a large window, for people far
    /// from the screen. Nothing: with several views, small ones, and for
    /// whoever uses a controller or a finger.
    pub couch: Option<bool>,
}

impl Options {
    /// As the original.
    pub fn vanilla() -> Self {
        Self {
            ui: wusel_ui_s3::Options::vanilla(),
            language: Language::English,
            styles: [Style::SettlersThree; Group::ALL.len()],
            ui_scale: None,
            panel_size: 100,
            zoom: (1.0, 1.0),
            free_zoom: false,
            zoom_to_pointer: false,
            smooth: false,
            drag: Drag::View,
            hide_dragging: false,
            solid: false,
            days: false,
            edge_scroll: true,
            scroll_speed: 50,
            more_keys: false,
            sites: Sites::Both,
            placement_preview: false,
            numbers: Numbers::Never,
            house_signs: Which::None,
            ranges: Rings::None,
            site_colors: None,
            attack_marks: false,
            button_hints: false,
            explain_refusals: false,
            rumble: false,
            pad: PadStyle::Mouse,
            order_ring: false,
            order_routes: false,
            keys: Layout::default(),
            couch: None,
        }
    }

    /// The original with what is only easier to use.
    pub fn vanilla_plus() -> Self {
        Self {
            ui: wusel_ui_s3::Options::plus(),
            zoom: (0.125, 3.0),
            free_zoom: true,
            more_keys: true,
            numbers: Numbers::Alike,
            button_hints: true,
            explain_refusals: true,
            attack_marks: true,
            rumble: true,
            pad: PadStyle::Strategy,
            order_ring: true,
            keys: Layout { same: true, wasd: false },
            ..Self::vanilla()
        }
    }

    pub fn recommended() -> Self {
        Self { placement_preview: true, house_signs: Which::Important, zoom: (0.125, 4.0), ..Self::vanilla_plus() }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::recommended()
    }
}
