//! Everything a player can do with a key or button, by name. Screens ask for
//! actions, never for keys.
//!
//! The same action may exist in several contexts with keys of its own:
//! `match.zoom_in` and `editor.zoom_in` are both [`Action::ZoomIn`].

/// Where an action counts. A screen names the contexts that are active, the
/// most important first (`&[Replay, Match, Global]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Context {
    Global,
    /// Screens that are walked through with arrows or a controller, with one
    /// thing marked at a time. The mouse can point there too.
    Menu,
    /// Screens made for a pointer only, such as the original games' menus: a
    /// controller moves the pointer there.
    Pointing,
    /// While text is typed; then it should be the only active context.
    Text,
    Match,
    /// Watching a recorded match; goes before `Match`.
    Replay,
    /// Choosing a player to take over from a recorded match.
    Takeover,
    /// The time bar: of a match that is played alone, and of a recorded one. Goes before `Match`,
    /// and after `Replay`.
    Past,
    /// Somebody has something in hand that they put on the land of a match in which they try
    /// things. Goes before `Past`.
    Lab,
    Editor,
    /// A round menu is open; goes before all others.
    Radial,
}

pub const CONTEXTS: [Context; 11] = [
    Context::Global,
    Context::Menu,
    Context::Pointing,
    Context::Text,
    Context::Match,
    Context::Replay,
    Context::Takeover,
    Context::Past,
    Context::Lab,
    Context::Editor,
    Context::Radial,
];

impl Context {
    pub fn id(self) -> &'static str {
        match self {
            Context::Global => "global",
            Context::Menu => "menu",
            Context::Pointing => "pointing",
            Context::Text => "text",
            Context::Match => "match",
            Context::Replay => "replay",
            Context::Takeover => "takeover",
            Context::Past => "past",
            Context::Lab => "lab",
            Context::Editor => "editor",
            Context::Radial => "radial",
        }
    }

    /// Whether both can be active with neither meant to go first, so that
    /// one key for two actions would be a mistake.
    pub fn clashes_with(self, other: Context) -> bool {
        self == other || self == Context::Global || other == Context::Global
    }
}

/// How an action uses its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Once per press.
    Press,
    /// Again and again while held (lists, brush size).
    Repeat,
    /// From press to release (selection box, painting, a round menu).
    Hold,
    /// As much as a stick is pushed (scrolling, pointer, zoom).
    Amount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Action {
    Fullscreen,
    Screenshot,
    /// Write to the makers of the program.
    Report,
    // walking through screens, lists and round menus
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    PreviousTab,
    NextTab,
    PageUp,
    PageDown,
    First,
    Last,
    Details,
    Extra,
    Search,
    /// All that explains something, on one page.
    Help,
    /// Where random maps are shown.
    NextMap,
    PreviousMap,
    ListUp,
    ListDown,
    /// Where the pointer is; `Hold`, for sliders and dragging.
    Click,
    RightClick,
    DeleteLetter,
    // the pointer and the map
    PointerUp,
    PointerDown,
    PointerLeft,
    PointerRight,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
    DragMap,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    /// The view in 3D: held, the mouse turns and tilts it.
    TurnMap,
    TurnLeft,
    TurnRight,
    TiltUp,
    TiltDown,
    /// On one's own feet through the land in 3D, or back up.
    Walk,
    /// The next graphics, one after the other.
    SwitchLook,
    /// The choice of how large everything is that lies upon the land opens or closes; or the next size at once, or the
    /// one before.
    ChooseSize,
    NextSize,
    PreviousSize,
    /// Everybody in their own colour, or in that of friends and enemies.
    RelationColours,
    /// The page that shows what is made of what.
    Chains,
    /// The page that compares everybody in the match.
    Standing,
    // match
    Select,
    SelectMore,
    Order,
    OrderAppend,
    Cancel,
    Halt,
    SelectSoldiers,
    NextGroup,
    PreviousGroup,
    Group(u8),
    MakeGroup(u8),
    GameMenu,
    CommandWheel,
    BuildMenu,
    SettlersMenu,
    GoodsMenu,
    MilitaryMenu,
    Statistics,
    Messages,
    LastMessage,
    GoHome,
    MinimapView,
    /// The small map larger, step by step, and closed again.
    LargeMap,
    /// The time, the frame rate and so on at the small map, or not.
    Numbers,
    NextOfKind,
    PreviousOfKind,
    StopWork,
    StopWorkOfKind,
    Demolish,
    WorkArea,
    AllWorkAreas,
    AllSigns,
    BuildingSites,
    RepeatBuilding,
    Pause,
    Faster,
    Slower,
    NormalSpeed,
    Chat,
    TeamChat,
    Ping,
    PingAttack,
    PingDefend,
    Draw,
    QuickSave,
    QuickLoad,
    TutorialNext,
    // replays
    JumpBack,
    JumpForward,
    OtherView,
    /// To the bar of a replay or of the time, and away from it again.
    ReplayBar,
    /// A film of what is seen begins, or ends.
    Film,
    // back and forth in time
    StepBack,
    StepForward,
    SecondBack,
    SecondForward,
    TenBack,
    TenForward,
    MinuteBack,
    MinuteForward,
    /// The end of what was played.
    Present,
    /// The panel of a match in which somebody tries things.
    TryThings,
    /// What is in hand goes where the pointer is, or away.
    PutHere,
    PutAway,
    // map editor
    Paint,
    Erase,
    PaintLine,
    /// Whatever is in the hand goes away: back to looking and selecting.
    DropTool,
    Pick,
    BrushBigger,
    BrushSmaller,
    Stronger,
    Weaker,
    ToolWheel,
    TerrainWheel,
    NextTool,
    PreviousTool,
    Tool(u8),
    Undo,
    Redo,
    Copy,
    Cut,
    Paste,
    DeleteSelected,
    SelectAll,
    Layers,
    CheckMap,
    TryMap,
    SaveMap,
    OpenMap,
    /// Added while running, such as "build a bakery" (`Actions::add`).
    Added(u16),
}

/// An action in one context: what keys are bound to.
#[derive(Clone, Debug, PartialEq)]
pub struct ActionInfo {
    pub context: Context,
    pub action: Action,
    /// The heading in the editor screen, also a text key.
    pub group: &'static str,
    /// The name in the settings file: `match.pause`. Never changes.
    pub id: String,
    /// English; screens translate by `text_key`.
    pub label: String,
    pub usage: Use,
}

impl ActionInfo {
    /// The key of its name in the language files.
    pub fn text_key(&self) -> String {
        format!("action-{}", self.id.replace(['.', '_', ':'], "-"))
    }
}

type Row = (Action, &'static str, &'static str, Use);

const GLOBAL: &[Row] = &[
    (Action::Fullscreen, "fullscreen", "Fullscreen", Use::Press),
    (Action::Screenshot, "screenshot", "Screenshot", Use::Press),
    (Action::Report, "report", "Report a bug", Use::Press),
];

const MENU: &[Row] = &[
    (Action::Up, "up", "Up", Use::Repeat),
    (Action::Down, "down", "Down", Use::Repeat),
    (Action::Left, "left", "Left", Use::Repeat),
    (Action::Right, "right", "Right", Use::Repeat),
    (Action::Confirm, "confirm", "Confirm", Use::Press),
    (Action::Back, "back", "Back", Use::Press),
    (Action::PreviousTab, "previous_tab", "Previous tab", Use::Press),
    (Action::NextTab, "next_tab", "Next tab", Use::Press),
    (Action::PageUp, "page_up", "Page up", Use::Repeat),
    (Action::PageDown, "page_down", "Page down", Use::Repeat),
    (Action::First, "first", "To the top", Use::Press),
    (Action::Last, "last", "To the bottom", Use::Press),
    (Action::Details, "details", "Details", Use::Press),
    (Action::Extra, "extra", "Further options", Use::Press),
    (Action::Search, "search", "Search", Use::Press),
    (Action::Help, "help", "Help", Use::Press),
    (Action::NextMap, "next_map", "Next random map", Use::Press),
    (Action::PreviousMap, "previous_map", "Previous random map", Use::Press),
    (Action::ListUp, "list_up", "Scroll list up", Use::Amount),
    (Action::ListDown, "list_down", "Scroll list down", Use::Amount),
    (Action::Click, "click", "Click", Use::Hold),
    (Action::RightClick, "right_click", "Right click", Use::Press),
];

const POINTER: &[Row] = &[
    (Action::PointerUp, "pointer_up", "Pointer up", Use::Amount),
    (Action::PointerDown, "pointer_down", "Pointer down", Use::Amount),
    (Action::PointerLeft, "pointer_left", "Pointer left", Use::Amount),
    (Action::PointerRight, "pointer_right", "Pointer right", Use::Amount),
];

const POINTING: &[Row] = &[
    (Action::Click, "click", "Click", Use::Hold),
    (Action::RightClick, "right_click", "Right click", Use::Press),
    (Action::Back, "back", "Back", Use::Press),
    (Action::ListUp, "list_up", "Scroll list up", Use::Amount),
    (Action::ListDown, "list_down", "Scroll list down", Use::Amount),
];

const TEXT: &[Row] = &[
    (Action::Confirm, "done", "Done", Use::Press),
    (Action::Cancel, "cancel", "Cancel", Use::Press),
    (Action::DeleteLetter, "delete", "Delete a letter", Use::Repeat),
];

const VIEW: &[Row] = &[
    (Action::ScrollUp, "scroll_up", "Move the map up", Use::Amount),
    (Action::ScrollDown, "scroll_down", "Move the map down", Use::Amount),
    (Action::ScrollLeft, "scroll_left", "Move the map left", Use::Amount),
    (Action::ScrollRight, "scroll_right", "Move the map right", Use::Amount),
    (Action::DragMap, "drag_map", "Drag the map", Use::Hold),
    (Action::ZoomIn, "zoom_in", "Zoom in", Use::Amount),
    (Action::ZoomOut, "zoom_out", "Zoom out", Use::Amount),
    (Action::ZoomReset, "zoom_reset", "Normal zoom", Use::Press),
];

/// Where the land can be seen in 3D.
const SOLID: &[Row] = &[
    (Action::TurnMap, "turn_map", "Turn and tilt the view", Use::Hold),
    (Action::TurnLeft, "turn_left", "Turn the view left", Use::Amount),
    (Action::TurnRight, "turn_right", "Turn the view right", Use::Amount),
    (Action::TiltUp, "tilt_up", "Look further up", Use::Amount),
    (Action::TiltDown, "tilt_down", "Look further down", Use::Amount),
    (Action::Walk, "walk", "Walk through the land, and back up", Use::Press),
];

const ORDERS: &[Row] = &[
    (Action::Select, "select", "Select, draw a selection box", Use::Hold),
    (Action::SelectMore, "select_more", "Add to the selection", Use::Hold),
    (Action::Order, "order", "Order: go, attack, work", Use::Press),
    (Action::OrderAppend, "order_append", "Order: add a way point", Use::Press),
    (Action::Cancel, "cancel", "Cancel, clear the selection", Use::Press),
    (Action::Halt, "halt", "Selected units stop", Use::Press),
    (Action::SelectSoldiers, "select_soldiers", "Select the soldiers in view", Use::Press),
    (Action::NextGroup, "next_group", "Next group", Use::Press),
    (Action::PreviousGroup, "previous_group", "Previous group", Use::Press),
];

const PANELS: &[Row] = &[
    (Action::GameMenu, "game_menu", "Game menu", Use::Press),
    (Action::CommandWheel, "command_wheel", "Command wheel", Use::Hold),
    (Action::BuildMenu, "build_menu", "Buildings", Use::Press),
    (Action::SettlersMenu, "settlers_menu", "Settlers", Use::Press),
    (Action::GoodsMenu, "goods_menu", "Goods", Use::Press),
    (Action::MilitaryMenu, "military_menu", "Military", Use::Press),
    (Action::Statistics, "statistics", "Statistics", Use::Press),
    (Action::PreviousTab, "previous_tab", "Previous page of the panel", Use::Press),
    (Action::NextTab, "next_tab", "Next page of the panel", Use::Press),
    (Action::Details, "details", "Details", Use::Press),
    (Action::SwitchLook, "switch_look", "Choose the graphics", Use::Press),
    (Action::ChooseSize, "choose_size", "Size of the interface", Use::Press),
    (Action::NextSize, "next_size", "Next size", Use::Press),
    (Action::PreviousSize, "previous_size", "Previous size", Use::Press),
    (Action::RelationColours, "relation_colours", "Friend and enemy colours", Use::Press),
    (Action::Chains, "chains", "Production chains", Use::Press),
    (Action::Standing, "standing", "Statistics of the match", Use::Press),
    (Action::Messages, "messages", "Messages", Use::Press),
    (Action::LastMessage, "last_message", "Go to the last message", Use::Press),
    (Action::GoHome, "go_home", "Go to the first building", Use::Press),
    (Action::MinimapView, "minimap_view", "Change the small map", Use::Press),
    (Action::LargeMap, "large_map", "Enlarge the small map", Use::Press),
    (Action::Numbers, "numbers", "Time and frame rate", Use::Press),
];

const BUILDINGS: &[Row] = &[
    (Action::NextOfKind, "next_of_kind", "Next building of this kind", Use::Press),
    (Action::PreviousOfKind, "previous_of_kind", "Previous building of this kind", Use::Press),
    (Action::StopWork, "stop_work", "Stop or continue work", Use::Press),
    (Action::StopWorkOfKind, "stop_work_of_kind", "Stop or continue work in all of this kind", Use::Press),
    (Action::Demolish, "demolish", "Demolish", Use::Press),
    (Action::WorkArea, "work_area", "Set the work area", Use::Press),
    (Action::AllWorkAreas, "all_work_areas", "Show all work areas", Use::Press),
    (Action::AllSigns, "all_signs", "Show all signs and ranges", Use::Press),
    (Action::BuildingSites, "building_sites", "Show where buildings fit", Use::Press),
    (Action::RepeatBuilding, "repeat_building", "Build the same again", Use::Press),
];

const GAME: &[Row] = &[
    (Action::Pause, "pause", "Pause", Use::Press),
    (Action::Faster, "faster", "Faster", Use::Press),
    (Action::Slower, "slower", "Slower", Use::Press),
    (Action::NormalSpeed, "normal_speed", "Normal speed", Use::Press),
    (Action::Chat, "chat", "Chat", Use::Press),
    (Action::TeamChat, "team_chat", "Chat with allies", Use::Press),
    (Action::Ping, "ping", "Show allies a place", Use::Press),
    (Action::PingAttack, "ping_attack", "Signal: attack here", Use::Press),
    (Action::PingDefend, "ping_defend", "Signal: help here", Use::Press),
    (Action::Draw, "draw", "Draw a line for allies", Use::Hold),
    (Action::QuickSave, "quick_save", "Quick save", Use::Press),
    (Action::QuickLoad, "quick_load", "Quick load", Use::Press),
    (Action::TutorialNext, "tutorial_next", "Go on in the tutorial", Use::Press),
];

const REPLAY: &[Row] = &[
    (Action::Pause, "pause", "Pause", Use::Press),
    (Action::Faster, "faster", "Faster", Use::Press),
    (Action::Slower, "slower", "Slower", Use::Press),
    (Action::JumpBack, "back", "10 minutes back", Use::Press),
    (Action::JumpForward, "forward", "10 minutes forward", Use::Press),
    (Action::OtherView, "view", "See another player", Use::Press),
    (Action::ReplayBar, "bar", "Buttons and who watches", Use::Press),
    (Action::Film, "film", "Begin or end a film", Use::Press),
];

const TAKEOVER: &[Row] = &[
    (Action::Confirm, "start", "Play on from here", Use::Press),
    (Action::Cancel, "cancel", "Cancel", Use::Press),
];

const PAST: &[Row] = &[
    (Action::TenBack, "ten_back", "10 seconds back", Use::Repeat),
    (Action::TenForward, "ten_forward", "10 seconds forward", Use::Repeat),
    (Action::MinuteBack, "minute_back", "1 minute back", Use::Repeat),
    (Action::MinuteForward, "minute_forward", "1 minute forward", Use::Repeat),
    (Action::SecondBack, "second_back", "1 second back", Use::Repeat),
    (Action::SecondForward, "second_forward", "1 second forward", Use::Repeat),
    (Action::StepBack, "step_back", "1 step back", Use::Repeat),
    (Action::StepForward, "step_forward", "1 step forward", Use::Repeat),
    (Action::Present, "present", "To the present", Use::Press),
    (Action::ReplayBar, "bar", "Show the time bar", Use::Press),
    (Action::TryThings, "lab", "Simulation", Use::Press),
];

const LAB: &[Row] = &[
    (Action::PutHere, "put", "Put it here", Use::Repeat),
    (Action::PutAway, "away", "Put it away", Use::Press),
];

const EDITOR: &[Row] = &[
    (Action::Paint, "paint", "Select, or use the tool", Use::Hold),
    (Action::Erase, "erase", "Erase, lower", Use::Hold),
    (Action::PaintLine, "paint_line", "Line from the last point", Use::Press),
    (Action::DropTool, "drop_tool", "Put the tool away", Use::Press),
    (Action::Pick, "pick", "Take from the map", Use::Press),
    (Action::BrushBigger, "brush_bigger", "Larger brush", Use::Repeat),
    (Action::BrushSmaller, "brush_smaller", "Smaller brush", Use::Repeat),
    (Action::Stronger, "stronger", "Stronger", Use::Repeat),
    (Action::Weaker, "weaker", "Weaker", Use::Repeat),
    (Action::ToolWheel, "tool_wheel", "Tool wheel", Use::Hold),
    (Action::TerrainWheel, "terrain_wheel", "Ground and object wheel", Use::Hold),
    (Action::NextTool, "next_tool", "Next tool", Use::Press),
    (Action::PreviousTool, "previous_tool", "Previous tool", Use::Press),
    (Action::Search, "search", "Search ground and objects", Use::Press),
    (Action::Undo, "undo", "Undo", Use::Repeat),
    (Action::Redo, "redo", "Redo", Use::Repeat),
    (Action::Copy, "copy", "Copy", Use::Press),
    (Action::Cut, "cut", "Cut", Use::Press),
    (Action::Paste, "paste", "Paste", Use::Press),
    (Action::DeleteSelected, "delete_selected", "Delete the selected", Use::Press),
    (Action::SelectAll, "select_all", "Select all", Use::Press),
    (Action::Layers, "layers", "Layers", Use::Press),
    (Action::CheckMap, "check_map", "Check the map", Use::Press),
    (Action::TryMap, "try_map", "Try it", Use::Press),
    (Action::SaveMap, "save_map", "Save", Use::Press),
    (Action::OpenMap, "open_map", "Open", Use::Press),
    (Action::Cancel, "cancel", "Cancel", Use::Press),
    (Action::GameMenu, "menu", "Editor menu", Use::Press),
];

const RADIAL: &[Row] = &[
    (Action::Up, "up", "Point up", Use::Amount),
    (Action::Down, "down", "Point down", Use::Amount),
    (Action::Left, "left", "Point left", Use::Amount),
    (Action::Right, "right", "Point right", Use::Amount),
    (Action::Confirm, "choose", "Choose", Use::Press),
    (Action::Cancel, "cancel", "Cancel", Use::Press),
    (Action::PreviousTab, "previous_page", "Previous page", Use::Press),
    (Action::NextTab, "next_page", "Next page", Use::Press),
];

/// Groups of units, and tools of the editor.
pub const NUMBERS: std::ops::RangeInclusive<u8> = 1..=9;

/// The list of all actions, those added while running included.
#[derive(Clone, Debug)]
pub struct Actions {
    list: Vec<ActionInfo>,
    added: u16,
}

impl Default for Actions {
    fn default() -> Self {
        Actions::new()
    }
}

impl Actions {
    pub fn new() -> Actions {
        let mut a = Actions { list: Vec::new(), added: 0 };
        a.rows(Context::Global, "general", GLOBAL);
        a.rows(Context::Menu, "menus", MENU);
        a.rows(Context::Pointing, "pointer", POINTER);
        a.rows(Context::Pointing, "pointer", POINTING);
        a.rows(Context::Text, "typing", TEXT);
        a.rows(Context::Match, "pointer", POINTER);
        a.rows(Context::Match, "view", VIEW);
        a.rows(Context::Match, "view", SOLID);
        a.rows(Context::Match, "orders", ORDERS);
        for n in NUMBERS {
            a.push(Context::Match, "orders", Action::Group(n), &format!("group_{n}"), &format!("Select group {n}"), Use::Press);
        }
        for n in NUMBERS {
            let id = format!("make_group_{n}");
            a.push(Context::Match, "orders", Action::MakeGroup(n), &id, &format!("Make group {n}"), Use::Press);
        }
        a.rows(Context::Match, "panels", PANELS);
        a.rows(Context::Match, "buildings", BUILDINGS);
        a.rows(Context::Match, "game", GAME);
        a.rows(Context::Replay, "replays", REPLAY);
        a.rows(Context::Takeover, "replays", TAKEOVER);
        a.rows(Context::Past, "replays", PAST);
        a.rows(Context::Lab, "replays", LAB);
        a.rows(Context::Editor, "pointer", POINTER);
        a.rows(Context::Editor, "view", VIEW);
        a.rows(Context::Editor, "editor", EDITOR);
        for n in NUMBERS {
            a.push(Context::Editor, "editor", Action::Tool(n), &format!("tool_{n}"), &format!("Tool {n}"), Use::Press);
        }
        a.rows(Context::Radial, "wheels", RADIAL);
        a
    }

    fn rows(&mut self, context: Context, group: &'static str, rows: &[Row]) {
        for (action, id, label, usage) in rows {
            self.push(context, group, *action, id, label, *usage);
        }
    }

    fn push(&mut self, context: Context, group: &'static str, action: Action, id: &str, label: &str, usage: Use) {
        let id = format!("{}.{id}", context.id());
        self.list.push(ActionInfo { context, action, group, id, label: label.to_string(), usage });
    }

    /// An action only this game or map has, such as one per building:
    /// `add(Match, "build", "build:s2:bakery", "Build: bakery", Press)`. The
    /// same id gives the same action again.
    pub fn add(&mut self, context: Context, group: &'static str, id: &str, label: &str, usage: Use) -> Action {
        // it becomes the name of a line in the settings file
        let id: String = id.chars().map(|c| if c.is_alphanumeric() || "_:-".contains(c) { c } else { '_' }).collect();
        if let Some(a) = self.by_id(&format!("{}.{id}", context.id())) {
            return a.action;
        }
        let action = Action::Added(self.added);
        self.added += 1;
        self.push(context, group, action, &id, label, usage);
        action
    }

    pub fn list(&self) -> &[ActionInfo] {
        &self.list
    }

    pub fn get(&self, context: Context, a: Action) -> Option<&ActionInfo> {
        self.list.iter().find(|i| i.action == a && i.context == context)
    }

    pub fn by_id(&self, id: &str) -> Option<&ActionInfo> {
        self.list.iter().find(|i| i.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_action_once_per_context_with_its_own_id() {
        let a = Actions::new();
        let ids: BTreeSet<&str> = a.list().iter().map(|i| i.id.as_str()).collect();
        let actions: BTreeSet<(Context, Action)> = a.list().iter().map(|i| (i.context, i.action)).collect();
        assert_eq!(ids.len(), a.list().len());
        assert_eq!(actions.len(), a.list().len());
        assert!(ids.iter().all(|i| i.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._".contains(&b))));
    }

    #[test]
    fn added_actions_keep_their_place() {
        let mut a = Actions::new();
        let b = a.add(Context::Match, "build", "build:s2:bakery", "Build: bakery", Use::Press);
        assert_eq!(b, Action::Added(0));
        assert_eq!(a.add(Context::Match, "build", "build:s2:bakery", "Build: bakery", Use::Press), b);
        assert_eq!(a.by_id("match.build:s2:bakery").unwrap().action, b);
        assert_eq!(a.get(Context::Match, b).unwrap().text_key(), "action-match-build-s2-bakery");
    }
}
