//! Which key, mouse button and controller button does what in a match of Settlers IV. The
//! keys are those of the original, with some more for what it did not have, or those that
//! every game has ([`wusel_input::alike`]); the player changes them on the page "Controls"
//! (`home::controls`).

use crate::options;
use crate::scene::hand::Mods;
use wusel_game::military::wt;
use wusel_input::action::{Action, Actions, Context, Use};
use wusel_input::alike::{self, Layout, REPORT};
use wusel_input::bindings::{Bindings, Slot};
use wusel_input::chord::{Chord, Input};
use wusel_input::controls::Controls;
use wusel_input::defaults::{Game, PadStyle, Profile};
use wusel_input::key;

/// Some of the selected units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// Soldiers of the highest level among them,
    Best,
    /// and of the lowest one.
    Lowest,
    Patrolling,
    /// Without any order.
    Idle,
    /// Whoever has lost any health at all.
    Hurt,
    /// Soldiers of this level,
    Level(u8),
    /// and those with this weapon (`wusel_game::military::wt`).
    Arm(u8),
}

/// Actions only this game has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Own {
    /// Selects those like the one that is clicked: near by,
    Alike,
    /// and further away.
    AllAlike,
    /// Go there without fighting or working.
    Straight,
    /// There and back again.
    Patrol,
    /// Of the selected ones only the badly wounded stay,
    Wounded,
    /// or only the others.
    Healthy,
    /// Only these of them stay.
    Only(Which),
    /// What one soldier has been ordered to do
    CopyWay,
    /// is what others are to do, too.
    PasteWay,
    /// The number 0 has a group, too.
    GroupZero,
    MakeGroupZero,
    /// The members of a group join the selected.
    AddGroup(u8),
    LastPlace,
    /// Back from there.
    NextPlace,
    /// Several houses at once: one more like that under the pointer,
    BuildLike,
    /// the settings of a house
    CopyHouse,
    /// for another one.
    PasteHouse,
    /// The last orders for houses are taken back
    TakeBack,
    /// and given again.
    GiveAgain,
    /// A house is torn down and built once more.
    BuildAgain,
    /// Whether the panel always asks before it pulls a building down.
    AskCrush,
    /// The next building site, or the one before.
    Site { back: bool },
    /// All own building sites are chosen together.
    AllSites,
    /// Nothing but the land is shown, and all the rest again.
    OnlyLand,
    /// The next building of the kind that does as this one does: is built, works or stands still,
    /// has priority or not.
    Same { back: bool },
    /// The next building that lacks something: somebody who works there, a tool, a soldier, a good.
    Needy,
    /// All building sites like the chosen one come first, or none of them any more;
    PriorityOfKind,
    /// no site at all does.
    NoPriority,
    /// Buttons of a page: priority of a site, soldiers into a tower and out of it, passengers and
    /// goods off a ship.
    Priority,
    FillTower,
    EmptyTower,
    Unload,
    /// What was said goes from the page of messages.
    ClearChat,
    Clock,
    /// A minute of the match passes as fast as it can (alone).
    SkipMinute,
    Players,
    /// A page that lists players has room for eight: those before,
    PlayersBack,
    /// or the next ones.
    PlayersNext,
    Settings,
    /// The help in words, with the interface of the original.
    Manual,
    /// A mistake or an idea is reported: with our interface, in the place of the help.
    Report,
    /// Building without materials, for whoever works on the engine.
    DebugBuild,
    /// A page of the panel: main tab and tab.
    Page(u8, u8),
    /// The building stops work or goes on, and the next one that does as it did is shown;
    StopNext,
    /// the same with the priority of a site.
    PriorityNext,
    /// To a building of this kind (as the game's files call it), and to the next one if its panel is
    /// open: a finished one before building sites.
    Workshop(&'static str),
    /// More or less of what is chosen on the page that is open.
    Amount(Step),
    /// The page with the ornaments,
    Ornaments,
    /// and one after the other of them to place.
    Ornament { back: bool },
    /// The building with this number on the page that is open, from 1.
    Nth(u8),
}

/// The buttons beside an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Less(u8),
    More(u8),
    /// As many as there can be.
    NoEnd,
    Nothing,
}

const OWN: [(Own, &str, &str, Use); 104] = [
    (Own::Alike, "s4_alike", "Select all like this nearby", Use::Hold),
    (Own::AllAlike, "s4_all_alike", "The same, further away", Use::Hold),
    (Own::Straight, "s4_straight", "Go there without fighting", Use::Press),
    (Own::Patrol, "s4_patrol", "Patrol", Use::Press),
    (Own::Wounded, "s4_wounded", "Only the wounded ones", Use::Press),
    (Own::Healthy, "s4_healthy", "Only the healthy ones", Use::Press),
    (Own::Only(Which::Best), "s4_best", "Only the highest level", Use::Press),
    (Own::Only(Which::Lowest), "s4_lowest", "Only the lowest level", Use::Press),
    (Own::Only(Which::Patrolling), "s4_patrolling", "Only those on patrol", Use::Press),
    (Own::Only(Which::Idle), "s4_idle", "Only those without orders", Use::Press),
    (Own::Only(Which::Hurt), "s4_hurt", "Only those with any wound", Use::Press),
    (Own::Only(Which::Level(1)), "s4_level_1", "Only level 1", Use::Press),
    (Own::Only(Which::Level(2)), "s4_level_2", "Only level 2", Use::Press),
    (Own::Only(Which::Level(3)), "s4_level_3", "Only level 3", Use::Press),
    (Own::Only(Which::Arm(wt::SWORD)), "s4_swords", "Only swordsmen", Use::Press),
    (Own::Only(Which::Arm(wt::BOW)), "s4_bows", "Only bowmen", Use::Press),
    (Own::Only(Which::Arm(wt::SPECIAL)), "s4_specials", "Only special soldiers", Use::Press),
    (Own::CopyWay, "s4_copy_way", "Copy soldiers' orders", Use::Press),
    (Own::PasteWay, "s4_paste_way", "Paste soldiers' orders", Use::Press),
    (Own::GroupZero, "s4_group_0", "Select group 0", Use::Press),
    (Own::MakeGroupZero, "s4_make_group_0", "Make group 0", Use::Press),
    (Own::AddGroup(1), "s4_add_group_1", "Add group 1", Use::Press),
    (Own::AddGroup(2), "s4_add_group_2", "Add group 2", Use::Press),
    (Own::AddGroup(3), "s4_add_group_3", "Add group 3", Use::Press),
    (Own::AddGroup(4), "s4_add_group_4", "Add group 4", Use::Press),
    (Own::AddGroup(5), "s4_add_group_5", "Add group 5", Use::Press),
    (Own::AddGroup(6), "s4_add_group_6", "Add group 6", Use::Press),
    (Own::AddGroup(7), "s4_add_group_7", "Add group 7", Use::Press),
    (Own::AddGroup(8), "s4_add_group_8", "Add group 8", Use::Press),
    (Own::AddGroup(9), "s4_add_group_9", "Add group 9", Use::Press),
    (Own::AddGroup(0), "s4_add_group_0", "Add group 0", Use::Press),
    (Own::LastPlace, "s4_last_place", "Back to the last place", Use::Press),
    (Own::NextPlace, "s4_next_place", "Forward to the next place", Use::Press),
    (Own::BuildLike, "s4_build_like", "Build what you point at", Use::Press),
    (Own::CopyHouse, "s4_copy_house", "Copy building settings", Use::Press),
    (Own::PasteHouse, "s4_paste_house", "Paste building settings", Use::Press),
    (Own::TakeBack, "s4_take_back", "Take back the last order", Use::Press),
    (Own::GiveAgain, "s4_give_again", "Give the order again", Use::Press),
    (Own::BuildAgain, "s4_build_again", "Tear down and build again", Use::Press),
    (Own::AskCrush, "s4_ask_crush", "Demolish confirmation on/off", Use::Press),
    (Own::Site { back: false }, "s4_next_site", "Next building site", Use::Press),
    (Own::Site { back: true }, "s4_previous_site", "Previous building site", Use::Press),
    (Own::AllSites, "s4_all_sites", "All building sites", Use::Press),
    (Own::OnlyLand, "s4_only_land", "Hide the interface", Use::Press),
    (Own::Same { back: false }, "s4_next_same", "Next one in the same state", Use::Press),
    (Own::Same { back: true }, "s4_previous_same", "Previous in the same state", Use::Press),
    (Own::Needy, "s4_next_needy", "Next one lacking something", Use::Press),
    (Own::Priority, "s4_priority", "Priority for a site", Use::Press),
    (Own::PriorityOfKind, "s4_priority_kind", "Priority for all of its kind", Use::Press),
    (Own::NoPriority, "s4_no_priority", "No priority for any site", Use::Press),
    (Own::FillTower, "s4_fill_tower", "Fill the tower", Use::Press),
    (Own::EmptyTower, "s4_empty_tower", "Empty the tower", Use::Press),
    (Own::Unload, "s4_unload", "Unload the ship", Use::Press),
    (Own::ClearChat, "s4_clear_chat", "Clear the chat", Use::Press),
    (Own::Clock, "s4_clock", "Clock", Use::Press),
    (Own::SkipMinute, "s4_skip_minute", "One minute ahead", Use::Press),
    (Own::Players, "s4_players", "Players", Use::Press),
    (Own::PlayersBack, "s4_players_back", "Lists of players: back", Use::Press),
    (Own::PlayersNext, "s4_players_next", "Lists of players: on", Use::Press),
    (Own::Settings, "s4_settings", "Settings", Use::Press),
    (Own::Manual, "s4_manual", "Manual", Use::Press),
    (Own::Report, "s4_report", "Report a bug", Use::Press),
    (Own::DebugBuild, "s4_debug_build", "Build without materials", Use::Press),
    (Own::Page(0, 0), "s4_build_basic", "Buildings: raw materials", Use::Press),
    (Own::Page(0, 1), "s4_build_metal", "Buildings: metal", Use::Press),
    (Own::Page(0, 2), "s4_build_food", "Buildings: food", Use::Press),
    (Own::Page(0, 3), "s4_build_others", "Buildings: others", Use::Press),
    (Own::Page(0, 4), "s4_build_military", "Buildings: military", Use::Press),
    (Own::Page(1, 0), "s4_population", "Settlers: overview", Use::Press),
    (Own::Page(1, 1), "s4_professions", "Professions", Use::Press),
    (Own::Page(1, 2), "s4_specialists", "Specialists", Use::Press),
    (Own::Page(1, 3), "s4_find", "Find settlers", Use::Press),
    (Own::Page(2, 0), "s4_stock", "Goods in stock", Use::Press),
    (Own::Page(2, 1), "s4_shares", "Distribution of goods", Use::Press),
    (Own::Page(2, 2), "s4_transport", "Order of transport", Use::Press),
    (Own::StopNext, "s4_stop_next", "Stop or start, then next", Use::Press),
    (Own::PriorityNext, "s4_priority_next", "Priority, then the next site", Use::Press),
    (Own::Workshop("TOOLSMITH"), "s4_go_toolsmith", "To the tool smith", Use::Press),
    (Own::Workshop("WEAPONSMITH"), "s4_go_weaponsmith", "To the weapon smith", Use::Press),
    (Own::Workshop("VEHICLEHALL"), "s4_go_vehicles", "To the vehicle hall", Use::Press),
    (Own::Workshop("BARRACKS"), "s4_go_barracks", "To the barracks", Use::Press),
    (Own::Workshop("SHIPYARDA"), "s4_go_shipyard", "To the shipyard", Use::Press),
    (Own::Amount(Step::Less(5)), "s4_less_5", "Amount: 5 fewer", Use::Press),
    (Own::Amount(Step::Less(1)), "s4_less_1", "Amount: 1 fewer", Use::Press),
    (Own::Amount(Step::More(1)), "s4_more_1", "Amount: 1 more", Use::Press),
    (Own::Amount(Step::More(5)), "s4_more_5", "Amount: 5 more", Use::Press),
    (Own::Amount(Step::NoEnd), "s4_no_end", "Amount: no limit", Use::Press),
    (Own::Amount(Step::Nothing), "s4_nothing", "Amount: none", Use::Press),
    (Own::Ornaments, "s4_ornaments", "Buildings: ornaments", Use::Press),
    (Own::Ornament { back: false }, "s4_next_ornament", "Next ornament", Use::Press),
    (Own::Ornament { back: true }, "s4_previous_ornament", "Previous ornament", Use::Press),
    (Own::Nth(1), "s4_nth_1", "Building 1 of the page", Use::Press),
    (Own::Nth(2), "s4_nth_2", "Building 2 of the page", Use::Press),
    (Own::Nth(3), "s4_nth_3", "Building 3 of the page", Use::Press),
    (Own::Nth(4), "s4_nth_4", "Building 4 of the page", Use::Press),
    (Own::Nth(5), "s4_nth_5", "Building 5 of the page", Use::Press),
    (Own::Nth(6), "s4_nth_6", "Building 6 of the page", Use::Press),
    (Own::Nth(7), "s4_nth_7", "Building 7 of the page", Use::Press),
    (Own::Nth(8), "s4_nth_8", "Building 8 of the page", Use::Press),
    (Own::Nth(9), "s4_nth_9", "Building 9 of the page", Use::Press),
    (Own::Nth(10), "s4_nth_10", "Building 10 of the page", Use::Press),
    (Own::Page(3, 1), "s4_statistics_land", "Statistics: land", Use::Press),
    (Own::Page(3, 2), "s4_statistics_goods", "Statistics: goods", Use::Press),
    (Own::Page(5, 1), "s4_task", "Task of the match", Use::Press),
];

/// The buildings that can be placed with a key of their own, as the game's files call them.
/// (The dark tribe has houses of its own.)
pub const HOUSES: [&str; 47] = [
    "WOODCUTTERHUT", "FORESTERHUT", "SAWMILL", "STONECUTTERHUT", "STONEMINE", "RESIDENCESMALL", "RESIDENCEMEDIUM",
    "RESIDENCEBIG", "COALMINE", "CHARCOALMAKER", "IRONMINE", "GOLDMINE", "SULFURMINE", "SMELTIRON", "SMELTGOLD",
    "TOOLSMITH", "WEAPONSMITH", "VEHICLEHALL", "FISHERHUT", "HUNTERHUT", "WATERWORKHUT", "GRAINFARM", "MILL", "BAKERY",
    "ANIMALRANCH", "SLAUGHTERHOUSE", "VINYARD", "BEEKEEPERHUT", "MEADMAKERHUT", "AGAVEFARMERHUT", "TEQUILAMAKERHUT",
    "SUNFLOWERFARMERHUT", "SUNFLOWEROILMAKERHUT", "DONKEYRANCH", "STORAGEAREA", "MARKETPLACE", "SHIPYARDA", "PORTA",
    "HEALERHUT", "SMALLTEMPLE", "BIGTEMPLE", "GUARDTOWERSMALL", "GUARDTOWERBIG", "LOOKOUTTOWER", "CASTLE", "BARRACKS",
    "AMMOMAKERHUT",
];

/// What an entry of the table stands for.
#[derive(Clone, Copy)]
enum Row {
    A(Action),
    O(Own),
}

/// Keys of the original; more keys; controller; more of the controller.
type Line = (Row, &'static str, &'static str, &'static str, &'static str);

#[rustfmt::skip]
const TABLE: &[Line] = {
    use Action::*;
    use Row::{A, O};
    &[
        (A(ScrollUp), "ArrowUp", "", "PadRightStickUp, PadUp", ""),
        (A(ScrollDown), "ArrowDown", "", "PadRightStickDown, PadDown", ""),
        (A(ScrollLeft), "ArrowLeft", "", "PadRightStickLeft, PadLeft", ""),
        (A(ScrollRight), "ArrowRight", "", "PadRightStickRight, PadRight", ""),
        (A(PointerUp), "", "", "PadLeftStickUp", ""),
        (A(PointerDown), "", "", "PadLeftStickDown", ""),
        (A(PointerLeft), "", "", "PadLeftStickLeft", ""),
        (A(PointerRight), "", "", "PadLeftStickRight", ""),
        (A(DragMap), "DragRight, DragMiddle", "", "", ""),
        // (Escape opens the menu when there is nothing to step back from)
        (A(Cancel), "", "", "", ""),
        (A(BuildMenu), "", "", "", ""),
        (A(NextGroup), "", "", "", ""),
        (A(PreviousGroup), "", "", "", ""),
        (A(ZoomIn), "WheelUp, PageUp, NumpadSubtract", "", "PadRightBumper", ""),
        (A(ZoomOut), "WheelDown, PageDown, NumpadAdd", "", "PadLeftBumper", ""),
        (A(ZoomReset), "", "NumpadDivide", "", "PadRightStick"),
        // (in 3D, see `SOLID`)
        (A(TurnMap), "DragMiddle", "", "", ""),
        (A(TurnLeft), "Ctrl+ArrowLeft", "", "", "PadNorth+PadRightStickLeft"),
        (A(TurnRight), "Ctrl+ArrowRight", "", "", "PadNorth+PadRightStickRight"),
        (A(TiltUp), "Ctrl+ArrowUp", "", "", "PadNorth+PadRightStickUp"),
        (A(TiltDown), "Ctrl+ArrowDown", "", "", "PadNorth+PadRightStickDown"),
        (A(Walk), "Ctrl+KeyW", "", "", ""),
        (A(SwitchLook), "", "", "", ""),
        (A(ChooseSize), "", "", "", ""),
        (A(NextSize), "", "", "", ""),
        (A(PreviousSize), "", "", "", ""),
        (A(RelationColours), "", "Shift+F2", "", ""),
        (A(Chains), "", "", "", ""),
        (A(Standing), "", "", "", ""),
        (A(Statistics), "", "", "", ""),
        (A(Select), "MouseLeft", "", "PadSouth, PadRightTrigger", ""),
        (A(SelectMore), "Ctrl+MouseLeft", "", "", ""),
        (O(Own::Alike), "Shift+MouseLeft", "", "", ""),
        (O(Own::AllAlike), "Alt+MouseLeft", "", "", ""),
        (A(Order), "MouseRight", "", "PadEast, PadLeftTrigger", ""),
        (A(OrderAppend), "Shift+MouseRight", "", "", ""),
        (O(Own::Patrol), "Ctrl+MouseRight", "", "", ""),
        (O(Own::Straight), "Alt+MouseRight", "", "", ""),
        (A(Halt), "KeyG", "", "", ""),
        (O(Own::Wounded), "Backspace", "", "", ""),
        (O(Own::Healthy), "Shift+Backspace", "", "", ""),
        (O(Own::Only(Which::Best)), "", "", "", ""),
        (O(Own::Only(Which::Lowest)), "", "", "", ""),
        (O(Own::Only(Which::Patrolling)), "", "", "", ""),
        (O(Own::Only(Which::Idle)), "", "", "", ""),
        (O(Own::Only(Which::Hurt)), "", "", "", ""),
        (O(Own::Only(Which::Level(1))), "", "", "", ""),
        (O(Own::Only(Which::Level(2))), "", "", "", ""),
        (O(Own::Only(Which::Level(3))), "", "", "", ""),
        (O(Own::Only(Which::Arm(wt::SWORD))), "", "", "", ""),
        (O(Own::Only(Which::Arm(wt::BOW))), "", "", "", ""),
        (O(Own::Only(Which::Arm(wt::SPECIAL))), "", "", "", ""),
        (O(Own::CopyWay), "", "", "", ""),
        (O(Own::PasteWay), "", "", "", ""),
        (A(SelectSoldiers), "", "Ctrl+KeyA", "", "PadLeftStick"),
        (O(Own::GroupZero), "Digit0", "", "", ""),
        (O(Own::MakeGroupZero), "Ctrl+Digit0", "", "", ""),
        (O(Own::AddGroup(1)), "Shift+Digit1", "", "", ""),
        (O(Own::AddGroup(2)), "Shift+Digit2", "", "", ""),
        (O(Own::AddGroup(3)), "Shift+Digit3", "", "", ""),
        (O(Own::AddGroup(4)), "Shift+Digit4", "", "", ""),
        (O(Own::AddGroup(5)), "Shift+Digit5", "", "", ""),
        (O(Own::AddGroup(6)), "Shift+Digit6", "", "", ""),
        (O(Own::AddGroup(7)), "Shift+Digit7", "", "", ""),
        (O(Own::AddGroup(8)), "Shift+Digit8", "", "", ""),
        (O(Own::AddGroup(9)), "Shift+Digit9", "", "", ""),
        (O(Own::AddGroup(0)), "Shift+Digit0", "", "", ""),
        (A(GameMenu), "Escape, BrowserBack", "", "PadMenu", ""),
        (A(LastMessage), "Space", "", "", "PadNorth"),
        (A(GoHome), "Home, KeyH", "", "", ""),
        (O(Own::LastPlace), "", "KeyB", "", "PadNorth+PadLeft"),
        (O(Own::NextPlace), "", "Shift+KeyB", "", "PadNorth+PadRight"),
        (O(Own::BuildLike), "", "Shift+KeyU", "", ""),
        (O(Own::CopyHouse), "", "Ctrl+KeyC", "", ""),
        (O(Own::PasteHouse), "", "Ctrl+KeyV", "", ""),
        (O(Own::TakeBack), "", "Ctrl+'z'", "", ""),
        (O(Own::GiveAgain), "", "Ctrl+'y', Ctrl+Shift+'z'", "", ""),
        (O(Own::BuildAgain), "", "Ctrl+Delete", "", ""),
        (O(Own::AskCrush), "", "Shift+Delete", "", ""),
        (O(Own::Site { back: false }), "", "", "", ""),
        (O(Own::Site { back: true }), "", "", "", ""),
        (O(Own::AllSites), "", "", "", ""),
        (O(Own::OnlyLand), "", "", "", ""),
        (O(Own::Same { back: false }), "", "", "", ""),
        (O(Own::Same { back: true }), "", "", "", ""),
        (O(Own::Needy), "", "", "", ""),
        (O(Own::Priority), "", "Alt+KeyQ", "", ""),
        (O(Own::PriorityOfKind), "", "Shift+Alt+KeyQ", "", ""),
        (O(Own::NoPriority), "", "Ctrl+KeyQ", "", ""),
        (O(Own::FillTower), "", "", "", ""),
        (O(Own::EmptyTower), "", "", "", ""),
        (O(Own::Unload), "", "", "", ""),
        (O(Own::ClearChat), "", "", "", ""),
        (A(NextOfKind), "", "KeyN", "", "PadWest"),
        (A(PreviousOfKind), "", "Shift+KeyN", "", ""),
        (A(StopWork), "", "KeyO", "", ""),
        (A(StopWorkOfKind), "", "Shift+KeyO", "", ""),
        (A(Demolish), "", "Delete", "", ""),
        (A(WorkArea), "", "KeyK", "", ""),
        (A(AllWorkAreas), "", "Shift+KeyK", "", ""),
        (A(AllSigns), "", "Ctrl+KeyK", "", ""),
        (A(RepeatBuilding), "", "KeyU", "", "PadNorth+PadUp"),
        (A(Pause), "KeyP, Pause", "", "", "PadNorth+PadMenu"),
        (A(Faster), "NumpadAdd, '+'", "", "", "PadNorth+PadRightBumper"),
        (A(Slower), "NumpadSubtract, '-'", "", "", "PadNorth+PadLeftBumper"),
        (A(NormalSpeed), "", "NumpadMultiply", "", ""),
        (A(Chat), "Enter, NumpadEnter", "", "", ""),
        (A(TeamChat), "", "Shift+Enter", "", ""),
        (A(Ping), "", "KeyJ, IntlBackslash", "", "PadNorth+PadSouth"),
        (A(PingAttack), "", "Ctrl+KeyJ", "", "PadNorth+PadWest"),
        (A(PingDefend), "", "Shift+KeyJ", "", "PadNorth+PadEast"),
        (A(Draw), "", "Alt+KeyJ", "", ""),
        (A(QuickSave), "F5, Ctrl+KeyS", "", "", ""),
        (A(QuickLoad), "Ctrl+KeyL", "", "", ""),
        (A(Numbers), "", "", "", ""),
        (A(LargeMap), "", "", "", ""),
        (O(Own::Clock), "F7", "", "", ""),
        (O(Own::SkipMinute), "F9, F12", "", "", "PadNorth+PadRightTrigger"),
        (O(Own::Players), "F6", "", "", ""),
        (O(Own::PlayersBack), "", "Shift+PageUp", "", ""),
        (O(Own::PlayersNext), "", "Shift+PageDown", "", ""),
        (O(Own::Settings), "", "", "", ""),
        // (only one of the two is there)
        (O(Own::Manual), "F1", "", "", "PadNorth+PadLeftTrigger"),
        (O(Own::Report), "F1", "", "", "PadNorth+PadLeftTrigger"),
        (O(Own::DebugBuild), "", "", "", ""),
        (O(Own::Page(0, 0)), "KeyQ", "", "", ""),
        (O(Own::Page(0, 1)), "KeyW", "", "", ""),
        (O(Own::Page(0, 2)), "KeyE", "", "", ""),
        (O(Own::Page(0, 3)), "KeyR", "", "", ""),
        (O(Own::Page(0, 4)), "KeyT", "", "", ""),
        (O(Own::Page(1, 0)), "KeyA", "", "", ""),
        (O(Own::Page(1, 1)), "KeyS", "", "", ""),
        (O(Own::Page(1, 2)), "KeyD", "", "", ""),
        (O(Own::Page(1, 3)), "KeyF", "", "", ""),
        (O(Own::Page(2, 0)), "KeyZ", "", "", ""),
        (O(Own::Page(2, 1)), "KeyX", "", "", ""),
        (O(Own::Page(2, 2)), "KeyC", "", "", ""),
        // (without a key until the player gives them one)
        (O(Own::StopNext), "", "", "", ""),
        (O(Own::PriorityNext), "", "", "", ""),
        (O(Own::Workshop("TOOLSMITH")), "", "", "", ""),
        (O(Own::Workshop("WEAPONSMITH")), "", "", "", ""),
        (O(Own::Workshop("VEHICLEHALL")), "", "", "", ""),
        (O(Own::Workshop("BARRACKS")), "", "", "", ""),
        (O(Own::Workshop("SHIPYARDA")), "", "", "", ""),
        (O(Own::Amount(Step::Less(5))), "", "", "", ""),
        (O(Own::Amount(Step::Less(1))), "", "", "", ""),
        (O(Own::Amount(Step::More(1))), "", "", "", ""),
        (O(Own::Amount(Step::More(5))), "", "", "", ""),
        (O(Own::Amount(Step::NoEnd)), "", "", "", ""),
        (O(Own::Amount(Step::Nothing)), "", "", "", ""),
        (O(Own::Ornaments), "", "", "", ""),
        (O(Own::Ornament { back: false }), "", "", "", ""),
        (O(Own::Ornament { back: true }), "", "", "", ""),
        (O(Own::Nth(1)), "", "", "", ""),
        (O(Own::Nth(2)), "", "", "", ""),
        (O(Own::Nth(3)), "", "", "", ""),
        (O(Own::Nth(4)), "", "", "", ""),
        (O(Own::Nth(5)), "", "", "", ""),
        (O(Own::Nth(6)), "", "", "", ""),
        (O(Own::Nth(7)), "", "", "", ""),
        (O(Own::Nth(8)), "", "", "", ""),
        (O(Own::Nth(9)), "", "", "", ""),
        (O(Own::Nth(10)), "", "", "", ""),
        (O(Own::Page(3, 1)), "", "", "", ""),
        (O(Own::Page(3, 2)), "", "", "", ""),
        (O(Own::Page(5, 1)), "", "", "", ""),
    ]
};

/// Only where the land is seen in 3D ([`Rules::solid`]).
const SOLID: [Action; 6] =
    [Action::TurnMap, Action::TurnLeft, Action::TurnRight, Action::TiltUp, Action::TiltDown, Action::Walk];

/// What the keys depend on besides the player's changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// Keys the original does not have.
    pub more: bool,
    /// The keys that every game has.
    pub same: bool,
    /// The letters W, A, S and D move the map; with Shift they open their pages.
    pub wasd: bool,
    /// The buttons of a controller are those for a strategy game, not those of a mouse.
    pub strategy: bool,
    /// + and − are for the speed, not for the zoom.
    pub speed: bool,
    pub fullscreen: bool,
    pub look: bool,
    pub chains: bool,
    pub standing: bool,
    pub settings: bool,
    pub debug: bool,
    pub houses: bool,
    pub back: bool,
    /// The land is seen in 3D, so the view can be turned: with the middle button, which else drags the map as the
    /// right one does.
    pub solid: bool,
    /// The interface is ours: a match has no help in words, and its key reports a mistake.
    pub ours: bool,
}

impl Rules {
    /// As the options say. `speed`: this match can go faster and slower.
    pub fn now(speed: bool) -> Self {
        let Layout { same, wasd } = options::keys();
        Self {
            more: options::on("more_keys"),
            same,
            wasd,
            strategy: options::on("pad_strategy"),
            speed,
            fullscreen: options::on("fullscreen_key"),
            look: Self::looks(same),
            chains: options::may_open_chains(),
            standing: options::may_compare(),
            settings: options::may_open_settings(),
            debug: options::on("debug_build_key"),
            houses: options::on("many_houses"),
            back: options::on("take_back"),
            solid: options::wants_solid(),
            ours: crate::flat::is_ours(),
        }
    }

    /// There are keys for the graphics. (Those of all games also say that there are no others; that of the original has
    /// another use then.)
    pub fn looks(same: bool) -> bool {
        options::wants_solid() || options::may_switch_pictures() && (same || crate::pictures::four_has_others())
    }

    /// Other keys than those of the table.
    fn instead(self, row: Row) -> Option<&'static str> {
        use Action::*;
        use Row::{A, O};
        Some(match row {
            A(ZoomIn) if self.speed => "WheelUp, PageUp",
            A(ZoomOut) if self.speed => "WheelDown, PageDown",
            A(Faster | Slower) if !self.speed => "",
            A(DragMap) if self.solid => "DragRight",
            A(a) if !self.solid && SOLID.contains(&a) => "",
            A(Chains) if self.chains => "Shift+F1",
            A(Standing) if self.standing => "Shift+F8",
            // (as in the History Editions of II and III; the original shows its clock with it)
            A(SwitchLook) if self.look => "F7",
            O(Own::Clock) if self.look => "Shift+F7",
            O(Own::DebugBuild) if self.debug => "KeyB",
            _ => return None,
        })
    }

    /// It does nothing at the moment, so it needs no key.
    fn off(self, id: &str) -> bool {
        match id {
            "global.fullscreen" => !self.fullscreen,
            "global.screenshot" | "global.report" => !self.more,
            "match.faster" | "match.slower" | "match.normal_speed" => !self.speed,
            "match.turn_map" | "match.turn_left" | "match.turn_right" | "match.tilt_up" | "match.tilt_down" | "match.walk" => !self.solid,
            "match.switch_look" => !self.look,
            "match.chains" => !self.chains,
            "match.standing" => !self.standing,
            "match.s4_settings" => !self.settings,
            "match.s4_debug_build" => !self.debug,
            "match.s4_take_back" | "match.s4_give_again" | "match.s4_build_again" => !self.back,
            "match.s4_build_like" | "match.s4_copy_house" | "match.s4_paste_house" | "match.s4_all_sites" => !self.houses,
            _ => false,
        }
    }
}

/// The actions of this game with what they are bound to.
#[derive(Clone)]
pub struct Keys {
    pub actions: Actions,
    pub bindings: Bindings,
    rules: Rules,
    own: [Action; OWN.len()],
    houses: [Action; HOUSES.len()],
}

/// A family of actions that are one mouse button, with keys held for the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Select,
    Order,
}

/// What a mouse button (or a key in its place) starts when it goes down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Start {
    pub select: bool,
    pub order: bool,
    pub drag: bool,
    /// The hand turns the view in 3D instead; `drag` is true, too.
    pub turn: bool,
    /// On the map, for allies.
    pub draw: bool,
    /// Shows the allies a place, or opens the wheel with more signals while it is held.
    pub signal: bool,
    /// Everything else, once: at once, or when it did not drag.
    pub other: Vec<Action>,
}

/// The pointer goes where the mouse is; keys do not move it here.
pub fn only_pad(action: Action) -> bool {
    use Action::*;
    matches!(action, PointerUp | PointerDown | PointerLeft | PointerRight)
}

/// Those that go on while a key is held: the system repeats it.
pub fn repeats(action: Action) -> bool {
    use Action::*;
    matches!(action, ScrollUp | ScrollDown | ScrollLeft | ScrollRight | ZoomIn | ZoomOut | Faster | Slower | TurnLeft | TurnRight | TiltUp | TiltDown)
}

/// `wusel-input`'s name for what is held.
pub fn held(shift: bool, ctrl: bool, alt: bool) -> key::Mods {
    let all = [(shift, key::Mods::SHIFT), (ctrl, key::Mods::CTRL), (alt, key::Mods::ALT)];
    all.into_iter().filter(|m| m.0).fold(key::Mods::NONE, |all, m| all.with(m.1))
}

/// The key that begins a line for the others, as people call it.
pub fn to_write() -> Option<String> {
    let keys = Keys::new(Rules::now(false), &crate::home::controls::read());
    let mut chords = keys.bindings.chords(Context::Match, Action::Chat).iter();
    chords.find(|c| Slot::of(c) == Slot::KeysAndMouse).map(|c| c.label(&key::Labels::default(), Default::default()))
}

impl Keys {
    pub fn new(rules: Rules, changes: &Controls) -> Self {
        let mut actions = Actions::new();
        let own = OWN.map(|(_, id, label, usage)| actions.add(Context::Match, "s4", id, label, usage));
        let houses = HOUSES.map(|name| {
            let name = name.to_lowercase();
            actions.add(Context::Match, "s4-place", &format!("s4_place_{name}"), &format!("Build: {name}"), Use::Press)
        });
        let pad = if rules.strategy { PadStyle::Strategy } else { PadStyle::Mouse };
        let profile = Profile { game: Game::S4, extras: rules.more, pad, keyboard_alone: false, paints: false };
        let keys = Self { bindings: Bindings::new(profile, &actions), actions, rules, own, houses };
        let layout = Layout { same: rules.same, wasd: rules.wasd };
        let bindings = alike::bindings(|more| keys.originals(more), rules.more, &keys.actions, layout, changes, &|i| {
            rules.off(&i.id) || i.context == Context::Match && !keys.has(i.action)
        });
        Self { bindings, ..keys }
    }

    /// The keys of the table above. `more`: also those the original does not have.
    fn originals(&self, more: bool) -> Bindings {
        let mut bindings = self.bindings.clone();
        for i in self.actions.list().iter().filter(|i| i.context == Context::Match) {
            // (controllers for strategy games have the same buttons in every game)
            let buttons = alike::of(&i.id).filter(|_| self.rules.strategy && self.has(i.action));
            bindings.set(Context::Match, i.action, &buttons.map_or_else(Vec::new, |f| f.buttons(PadStyle::Strategy)));
        }
        let read = |list: &str| if list.is_empty() { Vec::new() } else { Chord::parse_list(list).unwrap_or_default() };
        let rules = Rules { more, ..self.rules };
        for &(row, keys, more, pad, more_pad) in TABLE {
            let action = match row {
                Row::A(action) => action,
                Row::O(own) => self.action(own),
            };
            if matches!(row, Row::O(Own::Manual | Own::Report)) && !self.has(action) {
                continue;
            }
            let keys = rules.instead(row).unwrap_or(keys);
            // (the key is taken)
            let more = if rules.debug && matches!(row, Row::O(Own::LastPlace)) { "" } else { more };
            let (more, more_pad) = if rules.more { (more, more_pad) } else { ("", "") };
            let (pad, more_pad) = if rules.strategy { ("", "") } else { (pad, more_pad) };
            let buttons = bindings.chords(Context::Match, action).to_vec();
            let chords: Vec<Chord> = [keys, more, pad, more_pad].into_iter().flat_map(read).chain(buttons).collect();
            bindings.set(Context::Match, action, &chords);
        }
        for n in 1..=9 {
            bindings.set(Context::Match, Action::Group(n), &read(&format!("Digit{n}")));
            bindings.set(Context::Match, Action::MakeGroup(n), &read(&format!("Ctrl+Digit{n}")));
        }
        let full = match (rules.fullscreen, rules.strategy) {
            (true, false) => "F11, PadView",
            (true, true) => "F11",
            (false, _) => "",
        };
        bindings.set(Context::Global, Action::Fullscreen, &read(full));
        bindings.set(Context::Global, Action::Screenshot, &read(if rules.more { "PrintScreen, Ctrl+F12" } else { "" }));
        bindings.set(Context::Global, Action::Report, &read(REPORT));
        bindings
    }

    pub fn action(&self, own: Own) -> Action {
        self.own[OWN.iter().position(|o| o.0 == own).unwrap_or(0)]
    }

    /// The first key of it, as people call it; `None`: it has none.
    pub fn called(&self, own: Own) -> Option<String> {
        let mut chords = self.bindings.chords(Context::Match, self.action(own)).iter();
        chords.find(|c| Slot::of(c) == Slot::KeysAndMouse).map(|c| c.label(&key::Labels::default(), Default::default()))
    }

    pub fn own(&self, action: Action) -> Option<Own> {
        self.own.iter().position(|&a| a == action).map(|i| OWN[i].0)
    }

    /// The building that is placed with this, as the game's files call it.
    pub fn house(&self, action: Action) -> Option<&'static str> {
        self.houses.iter().position(|&a| a == action).map(|i| HOUSES[i])
    }

    /// It does something in this game.
    pub fn has(&self, action: Action) -> bool {
        matches!(action, Action::Group(1..=9) | Action::MakeGroup(1..=9))
            || self.houses.contains(&action)
            || TABLE.iter().any(|line| match line.0 {
                Row::A(a) => a == action && (self.rules.solid || !SOLID.contains(&a)),
                Row::O(Own::DebugBuild) => self.rules.debug && self.action(Own::DebugBuild) == action,
                Row::O(Own::Manual) => !self.rules.ours && self.action(Own::Manual) == action,
                Row::O(Own::Report) => self.rules.ours && self.action(Own::Report) == action,
                Row::O(own) => self.action(own) == action,
            })
    }

    /// All that can have a key in a match.
    pub fn all(&self) -> Vec<Action> {
        self.actions.list().iter().map(|i| i.action).filter(|a| self.has(*a)).collect()
    }

    /// What some inputs do. Ctrl and Shift together count as Alt, as in the original,
    /// unless a chord asks for both.
    fn find(&self, context: Context, inputs: &[Input], mods: key::Mods) -> Vec<(Action, Chord)> {
        let of = |mods| self.bindings.find(context, inputs, mods, &[]).into_iter().map(|(a, _, c)| (a, c)).collect::<Vec<_>>();
        let hits = of(mods);
        let two = mods.has(key::Mods::CTRL) && (mods.has(key::Mods::SHIFT) || mods.has(key::Mods::ALT));
        if !two || hits.iter().any(|h| h.1.mods.count() > 1) {
            return hits;
        }
        let one = Mods::new(mods.has(key::Mods::SHIFT), true, mods.has(key::Mods::ALT));
        of(held(one.shift, one.ctrl, one.alt))
    }

    /// What a key does that is pressed (`again`: that is held).
    pub fn pressed(&self, inputs: &[Input], mods: key::Mods, again: bool) -> Vec<Action> {
        let (always, here) = (self.find(Context::Global, inputs, mods), self.find(Context::Match, inputs, mods));
        // (Shift+F8 is not F8)
        let held = |hits: &[(Action, Chord)]| hits.iter().map(|h| h.1.weight()).max().unwrap_or(0);
        let mut all = if always.is_empty() || held(&here) > held(&always) { here } else { always };
        // (Ctrl+Q does not open the page of Q)
        let other = |c: Chord| [key::Mods::CTRL, key::Mods::ALT].iter().any(|m| mods.has(*m) && !c.mods.has(*m));
        all.retain(|&(a, c)| (self.loose(a) || !other(c)) && (!again || repeats(a)));
        all.into_iter().map(|a| a.0).collect()
    }

    /// Works whatever else is held.
    fn loose(&self, action: Action) -> bool {
        use Action::*;
        let own = |o| matches!(o, Own::Manual | Own::Report | Own::DebugBuild | Own::GroupZero | Own::MakeGroupZero | Own::AddGroup(_));
        matches!(action, Group(_) | MakeGroup(_) | GameMenu | Cancel | Fullscreen | QuickSave | QuickLoad | Chat | Pause)
            || repeats(action)
            || self.hand(action).is_some()
            || self.own(action).is_some_and(own)
    }

    /// Select and order, however they are meant.
    pub fn hand(&self, action: Action) -> Option<(Hand, Mods)> {
        let none = Mods::default();
        Some(match action {
            Action::Select => (Hand::Select, none),
            Action::SelectMore => (Hand::Select, Mods { ctrl: true, ..none }),
            Action::Order => (Hand::Order, none),
            Action::OrderAppend => (Hand::Order, Mods { shift: true, ..none }),
            other => match self.own(other)? {
                Own::Alike => (Hand::Select, Mods { shift: true, ..none }),
                Own::AllAlike => (Hand::Select, Mods { alt: true, ..none }),
                Own::Patrol => (Hand::Order, Mods { ctrl: true, ..none }),
                Own::Straight => (Hand::Order, Mods { alt: true, ..none }),
                _ => return None,
            },
        })
    }

    /// What a mouse button starts.
    pub fn start(&self, input: Input, mods: key::Mods) -> Start {
        let mut start = Start::default();
        if let Input::Mouse(b) = input {
            let does = self.find(Context::Match, &[Input::Drag(b)], mods);
            start.turn = does.iter().any(|h| h.0 == Action::TurnMap);
            start.drag = start.turn || does.iter().any(|h| h.0 == Action::DragMap);
        }
        for (action, _) in self.find(Context::Match, &[input], mods) {
            match self.hand(action) {
                Some((Hand::Select, _)) => start.select = true,
                Some((Hand::Order, _)) => start.order = true,
                None if action == Action::Draw => start.draw = true,
                None => start.other.push(action),
            }
        }
        // (a button that drags the map, too, gives the plain signal when it did not)
        if !start.drag && start.other.contains(&Action::Ping) {
            start.other.retain(|a| *a != Action::Ping);
            start.signal = true;
        }
        start
    }

    /// How a click is meant that this button (or key) makes while `mods` are held.
    pub fn meant(&self, hand: Hand, input: Input, mods: key::Mods) -> Mods {
        let hits = self.find(Context::Match, &[input], mods);
        let all = hits.into_iter().filter_map(|h| self.hand(h.0)).filter(|h| h.0 == hand);
        let sum = all.fold(Mods::default(), |s, (_, m)| Mods { shift: s.shift | m.shift, ctrl: s.ctrl | m.ctrl, alt: s.alt | m.alt });
        // (one after the other)
        Mods { ctrl: sum.ctrl && !sum.alt, ..sum }
    }

    /// The same for the button that usually does it: what the pointer shows.
    pub fn would_mean(&self, hand: Hand, mods: key::Mods) -> Mods {
        let usual = if hand == Hand::Select { Action::Select } else { Action::Order };
        let chord = self.bindings.hint(Context::Match, usual, Slot::KeysAndMouse);
        chord.map_or_else(Mods::default, |c| self.meant(hand, c.input, mods))
    }

    /// How the wheel is turned: its action, and whether it takes parts of a step.
    pub fn wheel(&self, dir: wusel_input::chord::Dir, mods: key::Mods) -> Vec<Action> {
        self.find(Context::Match, &[Input::Wheel(dir)], mods).into_iter().map(|h| h.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_input::key::{Key, Labels};

    const NONE: key::Mods = key::Mods::NONE;
    const SHIFT: key::Mods = key::Mods::SHIFT;
    const CTRL: key::Mods = key::Mods::CTRL;
    const ALT: key::Mods = key::Mods::ALT;

    fn all_rules() -> Vec<Rules> {
        let on = |n: u32, bit: u32| n >> bit & 1 != 0;
        let rules = |n| Rules {
            more: on(n, 0),
            wasd: on(n, 1),
            speed: on(n, 2),
            fullscreen: on(n, 3),
            look: on(n, 4),
            settings: on(n, 5),
            // (another thing that changes no other key)
            ours: on(n, 5),
            debug: on(n, 6),
            same: on(n, 7),
            strategy: on(n, 8),
            chains: on(n, 9),
            // (another key of the same kind)
            standing: on(n, 9),
            houses: on(n, 10),
            back: on(n, 10),
            solid: on(n, 11),
        };
        (0..4096).map(rules).collect()
    }

    fn keys(rules: Rules) -> Keys {
        Keys::new(rules, &Controls::default())
    }

    #[test]
    fn no_key_does_two_things() {
        for rules in all_rules() {
            assert_eq!(keys(rules).bindings.conflicts(&Labels::default()), [], "{rules:?}");
        }
    }

    /// In 3D the middle button turns the view; the flat map goes on being dragged with it.
    #[test]
    fn the_middle_button_turns_only_in_3d() {
        use wusel_input::device::MouseButton as Button;
        for rules in all_rules() {
            let keys = keys(rules);
            let start = |button| keys.start(Input::Mouse(button), NONE);
            assert_eq!(start(Button::Middle).turn, rules.solid, "{rules:?}");
            assert!(!start(Button::Right).turn && start(Button::Right).drag, "{rules:?}");
            assert!(SOLID.iter().all(|a| keys.has(*a) == rules.solid), "{rules:?}");
        }
    }

    /// Whichever keys a player has besides; without the keys that the original does not have they only open its page.
    #[test]
    fn keys_for_what_comes_first() {
        for rules in all_rules() {
            let k = keys(rules);
            let pressed = |mods| k.pressed(&[Input::Key(Key::KeyQ), Input::Char('q')], mods, false);
            let all = [(ALT, Own::Priority), (SHIFT.with(ALT), Own::PriorityOfKind), (CTRL, Own::NoPriority)];
            for (mods, own) in all {
                let what = if rules.more { vec![k.action(own)] } else { vec![] };
                assert_eq!(pressed(mods), what, "{mods:?} {rules:?}");
            }
            assert_eq!(pressed(NONE), [k.action(Own::Page(0, 0))], "{rules:?}");
        }
    }

    #[test]
    fn every_chord_can_be_read() {
        for line in TABLE {
            for chords in [line.1, line.2, line.3, line.4] {
                assert!(chords.is_empty() || Chord::parse_list(chords).is_some_and(|c| !c.is_empty()), "{chords}");
            }
        }
        let keys = keys(Rules::default());
        for (own, ..) in OWN {
            assert_eq!(keys.own(keys.action(own)), Some(own));
        }
    }

    /// What the keys did before they could be changed: whoever changes nothing notices
    /// nothing.
    #[test]
    fn the_old_keys_are_the_defaults() {
        use Action as A;
        let o = |own| (None, Some(own));
        let a = |a: Action| (Some(a), None);
        let page = |m, t| o(Own::Page(m, t));
        let nothing = (None, None);
        type What = (Option<Action>, Option<Own>);
        let plain: &[(Key, key::Mods, What)] = &[
            (Key::KeyQ, NONE, page(0, 0)),
            (Key::KeyW, NONE, page(0, 1)),
            (Key::KeyE, SHIFT, page(0, 2)),
            (Key::KeyR, NONE, page(0, 3)),
            (Key::KeyT, NONE, page(0, 4)),
            (Key::KeyA, NONE, page(1, 0)),
            (Key::KeyS, NONE, page(1, 1)),
            (Key::KeyD, NONE, page(1, 2)),
            (Key::KeyF, NONE, page(1, 3)),
            (Key::KeyZ, NONE, page(2, 0)),
            (Key::KeyX, NONE, page(2, 1)),
            (Key::KeyC, NONE, page(2, 2)),
            (Key::KeyQ, CTRL, nothing),
            (Key::KeyQ, ALT, nothing),
            (Key::KeyS, CTRL, a(A::QuickSave)),
            (Key::F5, NONE, a(A::QuickSave)),
            (Key::F9, NONE, o(Own::SkipMinute)),
            (Key::KeyL, CTRL, a(A::QuickLoad)),
            (Key::KeyL, NONE, nothing),
            (Key::F1, NONE, o(Own::Manual)),
            (Key::F6, NONE, o(Own::Players)),
            (Key::F7, NONE, o(Own::Clock)),
            (Key::F7, SHIFT, o(Own::Clock)),
            (Key::F12, NONE, o(Own::SkipMinute)),
            (Key::F12, SHIFT, o(Own::SkipMinute)),
            (Key::Space, NONE, a(A::LastMessage)),
            (Key::KeyH, SHIFT, a(A::GoHome)),
            (Key::Home, NONE, a(A::GoHome)),
            (Key::KeyG, NONE, a(A::Halt)),
            (Key::Backspace, NONE, o(Own::Wounded)),
            (Key::Backspace, SHIFT, o(Own::Healthy)),
            (Key::KeyP, CTRL, a(A::Pause)),
            (Key::Pause, NONE, a(A::Pause)),
            (Key::Enter, NONE, a(A::Chat)),
            (Key::NumpadEnter, NONE, a(A::Chat)),
            (Key::Escape, NONE, a(A::GameMenu)),
            (Key::PageUp, NONE, a(A::ZoomIn)),
            (Key::PageDown, ALT, a(A::ZoomOut)),
            (Key::PageDown, SHIFT, a(A::ZoomOut)),
            (Key::ArrowUp, NONE, a(A::ScrollUp)),
            (Key::Digit5, NONE, a(A::Group(5))),
            (Key::Digit5, ALT, a(A::Group(5))),
            (Key::Digit5, CTRL, a(A::MakeGroup(5))),
            (Key::Digit5, SHIFT, o(Own::AddGroup(5))),
            (Key::Digit5, CTRL.with(SHIFT), a(A::Group(5))),
            (Key::Digit0, NONE, o(Own::GroupZero)),
            (Key::Digit0, CTRL, o(Own::MakeGroupZero)),
            (Key::F11, NONE, nothing),
            (Key::KeyB, NONE, nothing),
            (Key::KeyN, NONE, nothing),
            (Key::Delete, NONE, nothing),
            (Key::KeyA, CTRL, nothing),
            (Key::NumpadDivide, NONE, nothing),
        ];
        let check = |rules: Rules, list: &[(Key, key::Mods, What)]| {
            let keys = keys(rules);
            for &(key, mods, (action, own)) in list {
                let wanted: Vec<Action> = action.or(own.map(|o| keys.action(o))).into_iter().collect();
                assert_eq!(keys.pressed(&[Input::Key(key)], mods, false), wanted, "{key:?} {mods:?} {rules:?}");
            }
        };
        let vanilla = Rules::default();
        check(vanilla, plain);
        check(vanilla, &[(Key::NumpadAdd, NONE, a(A::ZoomOut)), (Key::NumpadSubtract, NONE, a(A::ZoomIn))]);
        let more = Rules { speed: true, fullscreen: true, look: true, chains: true, standing: true, settings: true, ..vanilla };
        check(more, &[
            (Key::NumpadAdd, NONE, a(A::Faster)),
            (Key::NumpadSubtract, NONE, a(A::Slower)),
            (Key::F11, NONE, a(A::Fullscreen)),
            (Key::F7, SHIFT, o(Own::Clock)),
            (Key::F7, NONE, a(A::SwitchLook)),
            (Key::F1, SHIFT, a(A::Chains)),
            (Key::F8, SHIFT, a(A::Standing)),
            (Key::F12, SHIFT, o(Own::SkipMinute)),
            (Key::KeyW, NONE, page(0, 1)),
        ]);
        check(Rules { wasd: true, ..more }, &[
            (Key::KeyW, NONE, a(A::ScrollUp)),
            (Key::KeyA, NONE, a(A::ScrollLeft)),
            (Key::KeyS, CTRL, a(A::QuickSave)),
            (Key::KeyD, SHIFT, page(1, 2)),
            (Key::KeyE, NONE, page(0, 2)),
        ]);
        check(Rules { more: true, ..vanilla }, &[(Key::PageDown, SHIFT, o(Own::PlayersNext)), (Key::PageUp, NONE, a(A::ZoomIn))]);
        // the characters + and -, wherever they are
        assert_eq!(keys(more).pressed(&[Input::Key(Key::BracketRight), Input::Char('+')], NONE, true), [A::Faster]);
        assert_eq!(keys(vanilla).pressed(&[Input::Key(Key::BracketRight), Input::Char('+')], NONE, false), []);
        // held keys go on where that makes sense
        assert_eq!(keys(vanilla).pressed(&[Input::Key(Key::ArrowUp)], NONE, true), [A::ScrollUp]);
        assert_eq!(keys(vanilla).pressed(&[Input::Key(Key::KeyG)], NONE, true), []);
    }

    /// The help has the key as in the original; with our interface a mistake is reported with it, whatever else is
    /// set, and never both.
    #[test]
    fn one_key_for_help_or_report() {
        for rules in all_rules() {
            let keys = keys(rules);
            let (there, gone) = if rules.ours { (Own::Report, Own::Manual) } else { (Own::Manual, Own::Report) };
            assert_eq!(keys.pressed(&[Input::Key(Key::F1)], NONE, false), [keys.action(there)], "{rules:?}");
            assert!(keys.has(keys.action(there)) && !keys.has(keys.action(gone)), "{rules:?}");
            assert!(keys.bindings.chords(Context::Match, keys.action(gone)).is_empty(), "{rules:?}");
        }
    }

    /// With the keys that every game has.
    #[test]
    fn the_same_as_everywhere() {
        use Action as A;
        let rules = Rules { more: true, same: true, speed: true, fullscreen: true, look: true, chains: true, standing: true, settings: true, ..Rules::default() };
        let k = keys(rules);
        let o = |own| k.action(own);
        for (key, mods, action) in [
            (Key::F9, NONE, A::SwitchLook),
            (Key::F10, NONE, A::ChooseSize),
            (Key::F10, SHIFT, A::NextSize),
            (Key::F10, CTRL, A::PreviousSize),
            (Key::F8, NONE, A::Statistics),
            (Key::F1, SHIFT, A::Chains),
            (Key::F8, SHIFT, A::Standing),
            (Key::Escape, NONE, A::Cancel),
            (Key::KeyP, NONE, A::Pause),
            (Key::Tab, NONE, A::NextOfKind),
            (Key::Tab, SHIFT, A::PreviousOfKind),
            (Key::KeyL, NONE, A::LastMessage),
            // the original's own keys go on working
            (Key::Space, NONE, A::LastMessage),
            (Key::KeyZ, NONE, o(Own::Page(2, 0))),
            (Key::KeyI, NONE, o(Own::Page(2, 0))),
            (Key::KeyW, NONE, o(Own::Page(0, 1))),
            (Key::Enter, ALT, A::Fullscreen),
            (Key::F12, NONE, o(Own::SkipMinute)),
            (Key::F12, CTRL, A::Screenshot),
            (Key::End, NONE, A::Standing),
            (Key::KeyN, NONE, o(Own::NextPlace)),
            (Key::F1, CTRL, A::Report),
            (Key::PrintScreen, NONE, A::Screenshot),
        ] {
            let labels = Labels::default();
            let inputs = [Some(Input::Key(key)), labels.char_of(key).map(Input::Char)];
            assert_eq!(k.pressed(&inputs.into_iter().flatten().collect::<Vec<_>>(), mods, false), [action], "{key:?} {mods:?}");
        }
        // (Shift+F12 was another key once: it costs nobody a minute)
        assert_eq!(k.pressed(&[Input::Key(Key::F12)], SHIFT, false), []);
        // without the original's many keys only what it has a key for
        let few = keys(Rules { more: false, ..rules });
        assert_eq!(few.pressed(&[Input::Key(Key::Tab)], NONE, false), []);
        assert_eq!(few.pressed(&[Input::Key(Key::Escape)], NONE, false), [A::GameMenu]);
        assert_eq!(few.pressed(&[Input::Key(Key::F10)], NONE, false), []);
    }

    /// Whatever the options say, nothing that has a key or a button loses all of them.
    #[test]
    fn everything_keeps_a_key() {
        for rules in all_rules().into_iter().filter(|r| r.same || r.wasd || r.strategy) {
            let (now, before) = (keys(rules), keys(Rules { same: false, wasd: false, ..rules }));
            for i in now.actions.list().iter().filter(|i| i.context == Context::Match && now.has(i.action) && !rules.off(&i.id) && !(rules.same && alike::WITHOUT.contains(&&*i.id))) {
                let a = i.action;
                let n = |k: &Keys| k.bindings.chords(Context::Match, a).len();
                assert!(n(&now) > 0 || n(&before) == 0, "{a:?} {rules:?}");
            }
        }
    }

    /// What goes, is built anew, and whether it is asked first: one key, held with others.
    #[test]
    fn a_building_goes() {
        let k = keys(Rules { more: true, back: true, ..Rules::default() });
        for (mods, action) in [(NONE, Action::Demolish), (CTRL, k.action(Own::BuildAgain)), (SHIFT, k.action(Own::AskCrush))] {
            assert_eq!(k.pressed(&[Input::Key(Key::Delete)], mods, false), [action], "{mods:?}");
        }
    }

    /// What was added for whoever had it elsewhere takes no key away from anything.
    #[test]
    fn new_actions_wait_for_a_key() {
        let all = keys(Rules { more: true, ..Rules::default() });
        for own in [Own::StopNext, Own::Workshop("BARRACKS"), Own::Amount(Step::More(5)), Own::Ornaments, Own::Nth(10), Own::Page(3, 2)] {
            let action = all.action(own);
            assert!(all.own(action) == Some(own) && all.has(action), "{own:?}");
            assert!(all.bindings.chords(Context::Match, action).is_empty(), "{own:?}");
        }
    }

    #[test]
    fn buttons_mean_what_they_did() {
        use wusel_input::device::MouseButton::{Back, Left, Middle, Right};
        let k = keys(Rules { more: true, ..Rules::default() });
        let start = |b, mods| k.start(Input::Mouse(b), mods);
        for mods in [NONE, SHIFT, CTRL, ALT, CTRL.with(SHIFT)] {
            assert_eq!(start(Left, mods), Start { select: true, ..Start::default() });
            assert_eq!(start(Right, mods), Start { order: true, drag: true, ..Start::default() });
            assert_eq!(start(Middle, mods), Start { drag: true, ..Start::default() });
            assert_eq!(start(Back, mods), Start::default());
            // what is held means the same as before, for both buttons
            let old = Mods::new(mods.has(SHIFT), mods.has(CTRL), mods.has(ALT));
            assert_eq!(k.meant(Hand::Select, Input::Mouse(Left), mods), old, "{mods:?}");
            assert_eq!(k.meant(Hand::Order, Input::Mouse(Right), mods), old, "{mods:?}");
            assert_eq!(k.would_mean(Hand::Order, mods), old);
        }
        let both = SHIFT.with(ALT);
        assert_eq!(k.meant(Hand::Order, Input::Mouse(Right), both), Mods::new(true, false, true));
    }

    /// A button that drags the map does its other thing when it is only clicked.
    #[test]
    fn a_button_for_something_else() {
        let changes = Controls::parse("s4.keys.match.ping = MouseMiddle\ns4.keys.match.select = MouseRight\ns4.keys.match.order = MouseLeft");
        let k = Keys::new(Rules::default(), &changes);
        use wusel_input::device::MouseButton::{Left, Middle, Right};
        assert_eq!(k.start(Input::Mouse(Middle), NONE), Start { drag: true, other: vec![Action::Ping], ..Start::default() });
        // for the left hand
        assert_eq!(k.start(Input::Mouse(Right), NONE), Start { select: true, drag: true, ..Start::default() });
        assert_eq!(k.start(Input::Mouse(Left), NONE), Start { order: true, ..Start::default() });
    }
}
