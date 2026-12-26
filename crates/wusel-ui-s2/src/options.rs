//! Conveniences the original does not have, each of which can be switched
//! on. The engine shows them in its settings; [`Options::vanilla`] and
//! [`Options::plus`] are the values for the presets.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Windows can be pinned: they stay open until closed on purpose.
    pub pin_windows: bool,
    /// A window moved near another one or the edge of the screen joins it.
    pub snap_windows: bool,
    /// Sliders follow the pointer while it is held, and the mouse wheel.
    pub quick_sliders: bool,
    /// The values of sliders as numbers, and more colours in bars.
    pub percentages: bool,
    /// "3/6" below the goods in a building's window, and the goods of building sites.
    pub building_counts: bool,
    /// A button to the next building of the same kind.
    pub next_building: bool,
    /// A click in the lists of buildings shows one on the map.
    pub find_buildings: bool,
    /// Bring everything of a kind into one store.
    pub collect_goods: bool,
    /// Ships that explore the coast from a harbour.
    pub exploration: bool,
    /// Tools can be ordered in numbers.
    pub order_tools: bool,
    /// Occupation of harbour buildings has its own slider.
    pub harbor_soldiers: bool,
    /// Treaties with other players.
    pub diplomacy: bool,
    /// The statistics can begin at the lowest value instead of 0.
    pub statistics_from_lowest: bool,
    /// "2/5" in the ship register.
    pub ship_numbers: bool,
    /// The outline map has the map's proportions and a frame around what is seen. In the
    /// original it is always square.
    pub true_map: bool,
    /// Buttons that do nothing now are grey.
    pub grey_idle: bool,
    /// Where something can be built, the largest buildings are shown first. (The original begins
    /// with the huts.)
    pub largest_first: bool,
    /// The names of things beside the pointer. In the original some windows have a line for them,
    /// others do not tell.
    pub names_at_pointer: bool,
    /// Long texts have a scroll bar and the usual letters. The original has four buttons beside
    /// them, and letters that are all equally wide.
    pub scroll_bars: bool,
    /// The pointer stays where it is. In the original it jumps to the likely button of a place's
    /// window, and back when the window is closed.
    pub still_pointer: bool,
    /// While a match is paused the land stays bright and its places can be clicked.
    pub busy_pause: bool,
    /// In matches of the first game one click on a place opens its window (the original only
    /// puts its pointer there), and windows tell the names of things.
    pub direct_windows: bool,
    /// The health of soldiers in the windows of their buildings.
    pub soldier_health: bool,
    /// The range of a building in the building menu, and on the map around the place.
    pub ranges: bool,
    /// A window with what the computer players think.
    pub thoughts: bool,
    /// A button for the pictures of another game, and back.
    pub look_switch: bool,
    /// A button for the settings of the program.
    pub settings: bool,
    /// The same for whoever plays with fingers.
    pub touch_settings: bool,
    /// Buttons for what is made of what, in the windows of buildings, too.
    pub chains: bool,
    /// A button for the page that compares everybody in the match.
    pub standing: bool,
    /// A button beside the bar for the page with everything one can look up.
    pub help: bool,
    /// A button to write to the makers of the program.
    pub report: bool,
    /// The client has a page of its own for savegames ([`Action::Saves`]).
    pub client_saves: bool,
    /// It asks whoever wants to leave ([`Action::AskToLeave`]).
    pub client_asks: bool,
    /// How large the pointer is, in percent. 0: somebody else paints it.
    pub pointer_size: i32,
}

impl Options {
    /// As in the original.
    pub const fn vanilla() -> Self {
        Self {
            pin_windows: false,
            snap_windows: false,
            quick_sliders: false,
            percentages: false,
            building_counts: false,
            next_building: false,
            find_buildings: false,
            collect_goods: false,
            exploration: false,
            order_tools: false,
            harbor_soldiers: false,
            diplomacy: false,
            statistics_from_lowest: false,
            ship_numbers: false,
            true_map: false,
            grey_idle: false,
            largest_first: false,
            names_at_pointer: false,
            scroll_bars: false,
            still_pointer: false,
            busy_pause: false,
            direct_windows: false,
            soldier_health: false,
            ranges: false,
            thoughts: false,
            look_switch: false,
            settings: false,
            touch_settings: false,
            chains: false,
            standing: false,
            help: false,
            report: false,
            client_saves: false,
            client_asks: false,
            pointer_size: 100,
        }
    }

    /// The original with what makes it easier to use. What changes the rules
    /// (collecting goods, exploring, ordering tools, treaties) stays off.
    pub const fn plus() -> Self {
        Self {
            pin_windows: true,
            snap_windows: true,
            quick_sliders: true,
            percentages: true,
            building_counts: true,
            next_building: true,
            find_buildings: true,
            statistics_from_lowest: true,
            ship_numbers: true,
            true_map: true,
            grey_idle: true,
            largest_first: true,
            names_at_pointer: true,
            scroll_bars: true,
            still_pointer: true,
            busy_pause: true,
            direct_windows: true,
            ..Self::vanilla()
        }
    }

    /// Everything, also what needs support by the rules.
    pub const fn all() -> Self {
        Self {
            collect_goods: true,
            exploration: true,
            order_tools: true,
            harbor_soldiers: true,
            diplomacy: true,
            soldier_health: true,
            ranges: true,
            thoughts: true,
            look_switch: true,
            settings: true,
            touch_settings: true,
            chains: true,
            standing: true,
            help: true,
            report: true,
            ..Self::plus()
        }
    }
}
