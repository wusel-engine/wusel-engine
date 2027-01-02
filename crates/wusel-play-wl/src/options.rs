// SPDX-License-Identifier: GPL-3.0-or-later

//! What a client lets people choose, apart from the rules, and the values of
//! the three presets.

pub use wusel_input::alike::Layout;
pub use wusel_input::defaults::PadStyle;
pub use wusel_looks::guise::Guise;
pub use wusel_looks::wardrobe::{Folders, Style};
pub use wusel_players::Show as Numbers;
use wusel_view_s2::look::Group;

/// When the places for buildings are marked before the player has asked for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Places {
    /// As in the original.
    #[default]
    Off,
    /// With a finger: nothing below it tells what fits.
    Touch,
    Always,
}

/// What moves while the right mouse button is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drag {
    /// The view goes where the mouse goes.
    View,
    /// The land follows the mouse, as in the original.
    Land,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// Pixels of the screen for one of the interface; nothing: what fits.
    pub ui_scale: Option<f32>,
    /// That much larger or smaller, as far as there is room; the land stays as it is.
    pub panel_size: f32,
    /// The smallest and largest size of the land, times that of the interface.
    pub zoom: (f32, f32),
    /// Further out than the original, small maps until they are seen as a whole.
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
    /// After a building or a flag was put somewhere, a road from it begins, as in the original.
    pub road_follows: bool,
    /// The pointer goes to the first button of a window that has just opened
    /// beside it, as in the original: two clicks build.
    pub fast_click: bool,
    /// Steps where a road may go on, green to red by how steep they are.
    pub road_steps: bool,
    /// The right mouse button begins a road at an own flag, without a window, and sets
    /// a flag elsewhere.
    pub quick_orders: bool,
    /// Where something can be built.
    pub places: Places,
    /// Everybody's number on the small map and above military buildings.
    pub numbers: Numbers,
    /// Pictures of the buttons in use at the lower edge.
    pub button_hints: bool,
    /// Says why an order was refused. The original only ignores it.
    pub explain_refusals: bool,
    /// Controllers shake a little.
    pub rumble: bool,
    /// How a controller works.
    pub pad: PadStyle,
    /// The words on buttons that lead to what is made of what ([`crate::Out::Chains`]). `None`:
    /// there are none.
    pub chains: Option<String>,
    /// The same for the page that compares everybody in the match ([`crate::Out::Standing`]).
    pub standing: Option<String>,
    /// The same for the panel in which somebody tries things ([`crate::Out::TryThings`]), and a
    /// sentence about it.
    pub try_things: Option<[String; 2]>,
    /// The names of the page with everything one can look up ([`crate::Out::Help`]) and of the
    /// encyclopedia: both hang on the button for help then. `None`: it leads to the encyclopedia.
    pub help: Option<[String; 2]>,
    /// The same for writing to the makers of the program.
    pub report: Option<String>,
    /// The client has a page of its own for savegames ([`crate::Out::Saves`]).
    pub client_saves: bool,
    /// It asks whoever wants to leave ([`crate::Out::AskToLeave`]).
    pub client_asks: bool,
    /// Which keys everybody begins with.
    pub keys: Layout,
    /// Whose pictures each group has, in the order of [`Group::ALL`].
    pub styles: [Style; Group::ALL.len()],
    /// Who shows a tribe (by its name, such as `barbarians`), whatever the styles say about its
    /// houses, people and wares. All others look like whoever fits them.
    pub guises: Vec<(String, Guise)>,
    /// The words of the button for other pictures. Empty: neither the button nor the key is there.
    pub look_switch: String,
    /// Pictures of other games without visible pixels.
    pub smooth: bool,
    /// The land in 3D, seen from wherever one likes ([`crate::solid`]).
    pub solid: bool,
    /// There it gets evening and morning.
    pub days: bool,
    /// With the ground of another game the land fades out where nobody has been.
    pub soft_fog: bool,
    /// The name of what is under the pointer comes when that rests. In the original it is there at once.
    pub tips_rest: bool,
    /// How large the pointer is, times the original's. 0: somebody else paints it.
    pub pointer_size: f32,
    /// The windows of Settlers II, if the player has it. Only what they are like changes while a match
    /// goes on, not whether they are there.
    pub second_windows: Option<crate::second::Windows>,
}

impl Options {
    /// As the original.
    pub fn vanilla() -> Self {
        Self {
            ui_scale: None,
            panel_size: 1.0,
            zoom: (0.25, 4.0),
            free_zoom: false,
            zoom_to_pointer: false,
            drag: Drag::Land,
            hide_dragging: false,
            edge_scroll: false,
            scroll_speed: 800.0,
            road_follows: true,
            fast_click: true,
            road_steps: true,
            quick_orders: false,
            places: Places::Off,
            numbers: Numbers::Never,
            button_hints: false,
            explain_refusals: false,
            rumble: false,
            pad: PadStyle::Mouse,
            chains: None,
            standing: None,
            try_things: None,
            help: None,
            report: None,
            client_saves: false,
            client_asks: false,
            keys: Layout::default(),
            styles: [Style::Original; Group::ALL.len()],
            guises: Vec::new(),
            look_switch: String::new(),
            smooth: false,
            solid: false,
            days: false,
            soft_fog: true,
            tips_rest: false,
            pointer_size: 1.0,
            second_windows: None,
        }
    }

    /// The original with what is only easier to use.
    pub fn vanilla_plus() -> Self {
        Self { zoom: (0.125, 4.0), free_zoom: true, places: Places::Touch, numbers: Numbers::Alike, quick_orders: true, button_hints: true, tips_rest: true, explain_refusals: true, rumble: true, pad: PadStyle::Strategy, keys: Layout { same: true, wasd: false }, ..Self::vanilla() }
    }

    pub fn recommended() -> Self {
        Self { edge_scroll: true, ..Self::vanilla_plus() }
    }

    /// All pictures in one style. (Marks belong to the interface.)
    pub fn with_style(self, style: Style) -> Self {
        let styles = Group::ALL.map(|g| if g == Group::Marks { Style::Original } else { style });
        Self { styles, ..self }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::recommended()
    }
}
