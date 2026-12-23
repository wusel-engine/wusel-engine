// SPDX-License-Identifier: GPL-3.0-or-later

//! What a client lets people choose, apart from the rules, and the values of
//! the three presets.

pub use wusel_input::defaults::PadStyle;
pub use wusel_ui_s3::words::Language;

/// What moves while the right mouse button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// The view: the mouse goes right, so does the view.
    View,
    /// The land follows the mouse, as fingers do it.
    Land,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Conveniences of the panel and its pages.
    pub ui: wusel_ui_s3::Options,
    pub language: Language,
    /// Pixels of the screen for one of the interface; nothing: what fits.
    pub ui_scale: Option<u32>,

    /// The smallest and largest size of the land. The original knows only one.
    pub zoom: (f32, f32),
    /// Mouse wheel, stick and fingers zoom.
    pub free_zoom: bool,
    pub drag: Drag,
    /// The view moves while the pointer is at the edge of the view. Players can
    /// switch it in the game's own settings, too.
    pub edge_scroll: bool,
    /// The slider in the game's own settings, 0 to 100.
    pub scroll_speed: u8,

    /// Keys the original does not have: select all soldiers, halt, back to the
    /// last place and others.
    pub more_keys: bool,
    /// Dark houses on good places while a building is placed, and a bright one
    /// under the pointer where it fits. The original has a setting for it.
    pub site_houses: bool,
    /// The building under the pointer, and its work area, before it is placed.
    pub placement_preview: bool,
    /// Pictures of the buttons in use at the lower edge.
    pub button_hints: bool,
    /// Says why an order was refused. The original only beeps, or does nothing.
    pub explain_refusals: bool,
    /// Controllers shake a little.
    pub rumble: bool,
    /// How a controller works.
    pub pad: PadStyle,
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
            ui_scale: None,
            zoom: (1.0, 1.0),
            free_zoom: false,
            drag: Drag::View,
            edge_scroll: true,
            scroll_speed: 50,
            more_keys: false,
            site_houses: true,
            placement_preview: false,
            button_hints: false,
            explain_refusals: false,
            rumble: false,
            pad: PadStyle::Mouse,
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
            button_hints: true,
            explain_refusals: true,
            rumble: true,
            pad: PadStyle::Strategy,
            ..Self::vanilla()
        }
    }

    pub fn recommended() -> Self {
        Self { placement_preview: true, zoom: (0.125, 4.0), ..Self::vanilla_plus() }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::recommended()
    }
}
