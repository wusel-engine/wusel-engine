//! Conveniences the original does not have, each of which can be switched
//! on. The engine shows them in its settings; [`Options::vanilla`] and
//! [`Options::plus`] are the values for the presets.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Loading and the settings in the game menu too. The original has them
    /// only outside of a game.
    pub full_menu: bool,
    /// The names of goods below the pointer.
    pub goods_names: bool,
    /// The key of a tab below the pointer.
    pub show_keys: bool,
    /// Bars follow the pointer while it is held, and the mouse wheel changes
    /// bars and numbers.
    pub quick_bars: bool,
    /// How many buildings of a kind there are, in the building menus, as in the original.
    pub building_counts: bool,
    /// The names of the buildings on their pictures there.
    pub menu_names: bool,
    /// A button beside the small map that shows it larger, over the land.
    pub large_map: bool,
    /// A button to the next building of the same kind.
    pub next_building: bool,
    /// The page of a workshop says why it stands still, and how the last pieces
    /// of work went.
    pub reasons: bool,
    /// The soldiers of each arm and rank and how strong they are, on the page about soldiers.
    pub ranks: bool,
    /// After placing a building the next one of its kind can be placed.
    pub keep_placing: bool,
    /// Older messages can be read again.
    pub old_messages: bool,
    /// A double click selects all of the same kind nearby, like a click with
    /// Alt.
    pub double_click: bool,
    /// Alliances can be made and ended during the game.
    pub diplomacy: bool,
    /// A button in the game menu for the pictures of another game, and back.
    pub look_switch: bool,
    /// A button there for the settings of the program.
    pub all_settings: bool,
    /// The same for whoever plays with fingers.
    pub touch_settings: bool,
    /// A button there for how the match stands, and the numbers of the curve of
    /// what was made below the pointer.
    pub statistics: bool,
    /// Buttons for what is made of what, in the game menu and on the pages of buildings.
    pub chains: bool,
    /// A button in the game menu for the page that compares everybody in the match, and the goods
    /// in stock lead to how much of them was made.
    pub standing: bool,
    /// A button at the small map for the page with everything one can look up; those beside it
    /// have names then, too.
    pub help: bool,
    /// A button in the game menu to write to the makers of the program.
    pub report: bool,
    /// The client has a page of its own for savegames ([`Action::Saves`]).
    pub client_saves: bool,
    /// It asks whoever wants to leave ([`Action::AskToLeave`]).
    pub client_asks: bool,
    /// How large the pointer is, in percent of its own size, whatever the interface's is. 0: somebody else paints it.
    pub pointer_size: i32,
}

impl Options {
    /// As in the original.
    pub const fn vanilla() -> Self {
        Self {
            full_menu: false,
            goods_names: false,
            show_keys: false,
            quick_bars: false,
            building_counts: true,
            menu_names: false,
            large_map: false,
            next_building: false,
            reasons: false,
            ranks: false,
            keep_placing: false,
            old_messages: false,
            double_click: false,
            diplomacy: false,
            look_switch: false,
            all_settings: false,
            touch_settings: false,
            statistics: false,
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
    /// (alliances) stays off.
    pub const fn plus() -> Self {
        Self {
            full_menu: true,
            goods_names: true,
            show_keys: true,
            quick_bars: true,
            menu_names: true,
            large_map: true,
            next_building: true,
            reasons: true,
            ranks: true,
            keep_placing: true,
            old_messages: true,
            double_click: true,
            ..Self::vanilla()
        }
    }

    /// Everything, also what needs support by the rules.
    pub const fn all() -> Self {
        Self { diplomacy: true, look_switch: true, all_settings: true, touch_settings: true, statistics: true, chains: true, standing: true, help: true, report: true, ..Self::plus() }
    }
}
