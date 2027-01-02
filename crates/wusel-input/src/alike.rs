//! One function, one key: what can be done in more than one game has the same key, mouse
//! button and controller button in all of them, if the player wants it so (option `keys`).
//!
//! Each game first gives its own keys to its actions; [`apply`] then puts those of the table
//! here in their place. What only one game has keeps its key, unless the table needs that key
//! for something else. And where the original has another key for something of the table, that
//! one goes on working too, as long as nothing else needs it: whoever has pressed the space bar
//! for the places of buildings for years can go on doing so.

use crate::{
    action::{Action, ActionInfo, Actions, Context, Use},
    bindings::{Bindings, Clash, Slot},
    chord::{Chord, Input},
    controls::Controls,
    defaults::{PadStyle, Profile},
    key::{Key, Labels, Mods},
    kind::PadKind,
};

/// The key to report a mistake or an idea with, beside the own keys of a game: that is no order in a match but for
/// whoever makes the program, so the games have it whichever keys they have besides.
pub const REPORT: &str = "Ctrl+F1, F2, Ctrl+F11";

/// The same beside the own keys of a game that needs F2 for something else.
pub const REPORT_BESIDE: &str = "Ctrl+F11";

/// Which keys a game begins with, before the player's own changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Layout {
    /// The same in every game, instead of those of each original.
    pub same: bool,
    /// W, A, S and D move the map. What these letters did is done with Shift held.
    pub wasd: bool,
}

/// Something that can be done, whatever the games call it.
#[derive(Clone, Copy, Debug)]
pub struct Function {
    /// Its name in the player's file, for a key of all games: `match.pause`.
    pub id: &'static str,
    /// The names the games have for it, if they have their own.
    names: &'static [&'static str],
    keys: &'static str,
    /// Instead of these for a player with only the keyboard.
    alone: Option<&'static str>,
    /// Controller for strategy games; controller as a mouse.
    pads: [&'static str; 2],
    /// Besides, in the games that need it for nothing else.
    also: &'static str,
    /// It has no key, but a game that has one of its own for it keeps that, before anything else.
    kept: bool,
}

const fn f(id: &'static str, keys: &'static str, pad: &'static str, mouse: &'static str) -> Function {
    Function { id, names: &[], keys, alone: None, pads: [pad, mouse], also: "", kept: false }
}

impl Function {
    const fn alone(self, keys: &'static str) -> Self {
        Self { alone: Some(keys), ..self }
    }

    const fn named(self, names: &'static [&'static str]) -> Self {
        Self { names, ..self }
    }

    const fn also(self, keys: &'static str) -> Self {
        Self { also: keys, ..self }
    }

    const fn kept(self) -> Self {
        Self { kept: true, ..self }
    }

    /// What the games call it.
    pub fn names(&self) -> &[&'static str] {
        if self.names.is_empty() { std::slice::from_ref(&self.id) } else { self.names }
    }

    pub fn is(&self, id: &str) -> bool {
        self.id == id || self.names.contains(&id)
    }

    /// What it is bound to for such a player.
    pub fn chords(&self, p: Profile) -> Vec<Chord> {
        let keys = self.alone.filter(|_| p.keyboard_alone).unwrap_or(self.keys);
        read(keys).into_iter().chain(self.buttons(p.pad)).collect()
    }

    /// Of a controller.
    pub fn buttons(&self, style: PadStyle) -> Vec<Chord> {
        read(self.pads[(style == PadStyle::Mouse) as usize])
    }
}

fn read(list: &str) -> Vec<Chord> {
    if list.is_empty() { Vec::new() } else { Chord::parse_list(list).unwrap_or_default() }
}

/// The table, in the order of the page.
///
/// Where the originals disagree, the key is the one that most of them have, and if that does
/// not decide, that of Settlers IV, then III. The letters at the left (Q to T, A to G, Z to C)
/// open the pages of the side panel and are meant by their place; the others stand for a word
/// and are meant by what is written on them.
#[rustfmt::skip]
pub const TABLE: &[Function] = &[
    // the view
    f("match.scroll_up", "ArrowUp", "PadRightStickUp", "PadRightStickUp, PadUp"),
    f("match.scroll_down", "ArrowDown", "PadRightStickDown", "PadRightStickDown, PadDown"),
    f("match.scroll_left", "ArrowLeft", "PadRightStickLeft", "PadRightStickLeft, PadLeft"),
    f("match.scroll_right", "ArrowRight", "PadRightStickRight", "PadRightStickRight, PadRight"),
    f("match.drag_map", "DragRight, DragMiddle", "", "").alone(""),
    f("match.zoom_in", "WheelUp, PageUp", "PadLeftTrigger+PadRightStickUp", "PadRightBumper").alone("PageUp"),
    f("match.zoom_out", "WheelDown, PageDown", "PadLeftTrigger+PadRightStickDown", "PadLeftBumper").alone("PageDown"),
    f("match.zoom_reset", "NumpadDivide", "PadRightStick", "PadRightStick"),
    // (in 3D, and only there; a game that has it takes the middle button from the line above)
    f("match.turn_map", "", "", "").kept(),
    f("match.turn_left", "Ctrl+ArrowLeft", "PadRightTrigger+PadRightStickLeft", "PadNorth+PadRightStickLeft"),
    f("match.turn_right", "Ctrl+ArrowRight", "PadRightTrigger+PadRightStickRight", "PadNorth+PadRightStickRight"),
    f("match.tilt_up", "Ctrl+ArrowUp", "PadRightTrigger+PadRightStickUp", "PadNorth+PadRightStickUp"),
    f("match.tilt_down", "Ctrl+ArrowDown", "PadRightTrigger+PadRightStickDown", "PadNorth+PadRightStickDown"),
    // (W alone is a page in III and IV; whoever has nothing else on it walks with that, too)
    f("match.walk", "Ctrl+KeyW", "", ""),
    // (the menu knows no controller, so that one goes straight to the next)
    f("match.switch_look", "F9", "PadLeftTrigger+PadRight", ""),
    f("match.choose_size", "F10", "", ""),
    f("match.next_size", "Shift+F10", "", ""),
    f("match.previous_size", "Ctrl+F10", "", ""),
    f("match.relation_colours", "", "", ""),
    f("match.minimap_view", "'m'", "PadView", "PadNorth+PadView"),
    f("match.go_home", "Home, 'h'", "PadDown", ""),
    f("match.last_place", "'b'", "PadRightTrigger+PadLeft", "PadNorth+PadLeft")
        .named(&["match.s2_last_place", "match.s3_last_place", "match.s4_last_place", "match.wl_last_place"]),
    f("match.next_place", "'n', Shift+'b'", "PadRightTrigger+PadRight", "PadNorth+PadRight")
        .named(&["match.s3_next_place", "match.s4_next_place"]),
    // the game
    f("match.game_menu", "", "PadMenu", "PadMenu"),
    // (they stand in the game menu, and whoever wants a key for them gives it one)
    f("match.settings", "", "", "").named(&["match.s2_settings", "match.s3_settings", "match.s4_settings"]),
    f("match.help", "F1", "PadRightTrigger+PadLeftStick", "PadNorth+PadLeftTrigger")
        .named(&["match.s2_keyboard", "match.s3_help", "match.s4_manual", "match.wl_help"]),
    f("match.chains", "Shift+F1", "", ""),
    f("match.quick_save", "F5, Ctrl+'s'", "", ""),
    f("match.quick_load", "Ctrl+'l'", "", ""),
    f("match.quit", "Ctrl+'q'", "", "").named(&["match.s2_quit", "match.wl_quit"]),
    f("match.pause", "'p', Pause", "PadLeftTrigger+PadMenu", "PadNorth+PadMenu"),
    f("match.faster", "NumpadAdd, '+'", "PadLeftTrigger+PadUp", "PadNorth+PadRightBumper"),
    f("match.slower", "NumpadSubtract, '-'", "PadLeftTrigger+PadDown", "PadNorth+PadLeftBumper"),
    f("match.normal_speed", "NumpadMultiply", "", ""),
    f("match.skip_minute", "F12", "PadRightTrigger+PadMenu", "PadNorth+PadRightTrigger")
        .named(&["match.s2_skip_minute", "match.s3_skip_minute", "match.s4_skip_minute", "match.wl_skip_minute"]),
    f("global.fullscreen", "F11, Alt+Enter", "", "PadView"),
    f("global.screenshot", "PrintScreen, Ctrl+F12", "", ""),
    f("global.report", "Ctrl+F1", "", ""),
    // together
    f("match.chat", "Enter, NumpadEnter", "", ""),
    f("match.team_chat", "Shift+Enter", "", ""),
    // (and the key to the right of the left Shift, which has < on many keyboards, and is missing on others)
    f("match.ping", "'j', IntlBackslash", "PadLeftStick", "PadLeftStick"),
    f("match.ping_attack", "Ctrl+'j'", "PadLeftTrigger+PadLeftStick", "PadNorth+PadLeftStick"),
    f("match.ping_defend", "Shift+'j'", "PadLeftTrigger+PadRightStick", "PadNorth+PadRightStick"),
    f("match.last_message", "'l'", "PadUp", "PadNorth+PadDown").named(&["match.last_message", "match.wl_news_place"])
        .also("Space"),
    f("match.messages", "'n'", "PadLeft", ""),
    f("match.players", "", "", "").named(&["match.s4_players", "match.wl_players"]),
    f("match.statistics", "F8", "PadLeftTrigger+PadView", ""),
    f("match.standing", "End, Shift+F8", "PadRightTrigger+PadRightStick", ""),
    // buildings
    f("match.building_sites", "Space", "PadRight", "PadNorth").alone("KeyQ"),
    f("match.build_menu", "", "PadNorth", "PadNorth"),
    f("match.repeat_building", "'u'", "PadLeftTrigger+PadLeft", "PadNorth+PadUp"),
    f("match.next_of_kind", "Tab", "PadRightBumper", "PadNorth+PadEast"),
    f("match.previous_of_kind", "Shift+Tab", "PadLeftTrigger+PadRightBumper", ""),
    f("match.stop_work", "'o'", "PadRightTrigger+PadRightBumper", ""),
    f("match.stop_work_of_kind", "Shift+'o'", "", ""),
    f("match.work_area", "'k'", "PadRightTrigger+PadUp", ""),
    f("match.all_work_areas", "Shift+'k'", "", ""),
    f("match.all_signs", "Ctrl+'k'", "", ""),
    f("match.demolish", "Delete", "", ""),
    f("match.names", "'c'", "PadLeftBumper", "").named(&["match.s2_names", "match.wl_names"]),
    f("match.productivity", "Shift+'c'", "PadLeftTrigger+PadLeftBumper", "")
        .named(&["match.s2_productivity", "match.wl_status"]),
    // pages and windows
    f("match.main_menu", "Shift+'m'", "PadNorth", "").named(&["match.s2_main_menu", "match.wl_main_menu"]),
    f("match.bar", "", "PadLeftTrigger+PadNorth", "PadNorth+PadWest").alone("F4").named(&["match.s2_bar", "match.s3_bar"]),
    f("match.stock", "'i'", "PadRightTrigger+PadView", "")
        .named(&["match.goods_menu", "match.s3_stock", "match.s4_stock"]),
    f("match.build_basic", "KeyQ", "", "").alone("").named(&["match.s3_build_resources", "match.s4_build_basic"]),
    f("match.build_food", "KeyE", "", "").alone("").named(&["match.s3_build_food", "match.s4_build_food"]),
    f("match.build_others", "KeyR", "", "").named(&["match.s3_build_others", "match.s4_build_others"]),
    f("match.build_military", "KeyT", "", "").named(&["match.s3_build_military", "match.s4_build_military"]),
    f("match.population", "KeyA", "", "").alone("KeyZ").named(&["match.s3_population", "match.s4_population"]),
    f("match.professions", "KeyS", "", "").alone("KeyX").named(&["match.s3_professions", "match.s4_professions"]),
    f("match.shares", "KeyX", "", "").alone("").named(&["match.s3_shares", "match.s4_shares"]),
    f("match.transport", "KeyC", "", "").alone("").named(&["match.s3_transport", "match.s4_transport"]),
    // orders
    f("match.select", "MouseLeft", "PadSouth", "PadSouth, PadRightTrigger").alone("Space"),
    f("match.select_more", "Ctrl+MouseLeft", "PadLeftTrigger+PadSouth", "").alone("Ctrl+Space"),
    f("match.select_alike", "Shift+MouseLeft", "PadRightTrigger+PadSouth", "").alone("Shift+Space")
        .named(&["match.s3_select_kind", "match.s4_alike"]),
    f("match.order", "MouseRight", "PadWest", "PadEast, PadLeftTrigger").alone("KeyE"),
    f("match.order_append", "Shift+MouseRight", "PadLeftTrigger+PadWest", "").alone("Shift+KeyE"),
    f("match.patrol", "Ctrl+MouseRight", "PadRightTrigger+PadEast", "").alone("Ctrl+KeyE")
        .named(&["match.s3_patrol", "match.s4_patrol"]),
    f("match.straight", "Alt+MouseRight", "PadRightTrigger+PadWest", "").alone("Alt+KeyE")
        .named(&["match.s3_straight", "match.s4_straight"]),
    f("match.cancel", "Escape, BrowserBack", "PadEast", "PadWest"),
    f("match.halt", "'g'", "PadLeftTrigger+PadEast", ""),
    f("match.wounded", "Backspace", "PadRightTrigger+PadLeftBumper", "").named(&["match.s3_wounded", "match.s4_wounded"]),
    f("match.select_soldiers", "Ctrl+'a'", "PadLeftBumper", "PadNorth+PadSouth"),
    f("match.next_group", "", "PadRight", ""),
    f("match.previous_group", "", "PadLeft", ""),
    f("match.group_1", "Digit1", "", ""),
    f("match.group_2", "Digit2", "", ""),
    f("match.group_3", "Digit3", "", ""),
    f("match.group_4", "Digit4", "", ""),
    f("match.group_5", "Digit5", "", ""),
    f("match.group_6", "Digit6", "", ""),
    f("match.group_7", "Digit7", "", ""),
    f("match.group_8", "Digit8", "", ""),
    f("match.group_9", "Digit9", "", ""),
    f("match.make_group_1", "Ctrl+Digit1", "", ""),
    f("match.make_group_2", "Ctrl+Digit2", "", ""),
    f("match.make_group_3", "Ctrl+Digit3", "", ""),
    f("match.make_group_4", "Ctrl+Digit4", "", ""),
    f("match.make_group_5", "Ctrl+Digit5", "", ""),
    f("match.make_group_6", "Ctrl+Digit6", "", ""),
    f("match.make_group_7", "Ctrl+Digit7", "", ""),
    f("match.make_group_8", "Ctrl+Digit8", "", ""),
    f("match.make_group_9", "Ctrl+Digit9", "", ""),
    // of a controller, or for somebody who has only the keyboard
    f("match.pointer_up", "", "PadLeftStickUp", "PadLeftStickUp").alone("KeyW"),
    f("match.pointer_down", "", "PadLeftStickDown", "PadLeftStickDown").alone("KeyS"),
    f("match.pointer_left", "", "PadLeftStickLeft", "PadLeftStickLeft").alone("KeyA"),
    f("match.pointer_right", "", "PadLeftStickRight", "PadLeftStickRight").alone("KeyD"),

    // What only one game has, where the key it had is needed above.
    f("match.s2_read_me", "Alt+F1", "", ""),
    f("match.s2_music", "Ctrl+'m'", "", ""),
    f("match.s3_select_near", "Alt+MouseLeft", "PadRightTrigger+PadNorth", "").alone("Alt+Space"),
    f("match.s3_keep_group", "Ctrl+'g'", "PadRightTrigger+PadDown", ""),
    f("match.s3_louder", "Ctrl+NumpadAdd, Ctrl+'+'", "", ""),
    f("match.s3_quieter", "Ctrl+NumpadSubtract, Ctrl+'-'", "", ""),
    f("match.s3_soldiers", "KeyD", "", "").alone("KeyC"),
    f("match.s3_tools", "KeyF", "", ""),
    f("match.s4_all_alike", "Alt+MouseLeft", "PadRightTrigger+PadNorth", ""),
    f("match.s4_healthy", "Shift+Backspace", "PadLeftTrigger+PadLeftBumper", ""),
    // (with our interface it stands where the help is in the other games)
    f("match.s4_report", "F1", "PadRightTrigger+PadLeftStick", "PadNorth+PadLeftTrigger"),
    f("match.s4_debug_build", "Ctrl+'b'", "", ""),
    f("match.wl_wares", "Ctrl+'p'", "", ""),
    f("match.wl_buildings", "Ctrl+'b'", "", ""),
    f("match.wl_levels", "Ctrl+'c'", "", ""),
];

/// The function that a game calls `id`.
pub fn of(id: &str) -> Option<&'static Function> {
    TABLE.iter().find(|f| f.is(id))
}

/// What somebody plays a game with. `own`: the keys the game gives itself, with or without
/// those that the original does not have (`extras`); then come those of the table, and last
/// what the player has changed. `off`: what does nothing here and shall have no key.
pub fn bindings(
    own: impl Fn(bool) -> Bindings,
    extras: bool,
    actions: &Actions,
    layout: Layout,
    changes: &Controls,
    off: &dyn Fn(&ActionInfo) -> bool,
) -> Bindings {
    let mut b = own(extras);
    apply(&mut b, &own(false), actions, layout, off);
    if layout.same {
        changes.apply_common(&mut b, actions);
    }
    let mut b = b.as_defaults();
    changes.apply(&mut b, actions);
    // (with the original's keys alone they do what they did there)
    if layout.same || extras {
        let time = |i: &&ActionInfo| i.id == "match.s2_speed" || TIME.iter().any(|t| of(t).is_some_and(|f| f.is(&i.id)));
        b.be_exact(actions.list().iter().filter(time).map(|i| (i.context, i.action)).collect());
    }
    b
}

/// What changes the speed or the time of the match: no slip of a finger does that.
const TIME: [&str; 4] = ["match.skip_minute", "match.faster", "match.slower", "match.normal_speed"];

/// The functions themselves with their keys, for a page that changes them for all games at
/// once ([`Whose::All`](crate::controls::Whose::All)). `solid`: the land of some game is seen in 3D, where the
/// middle button turns the view.
pub fn functions(profile: Profile, layout: Layout, solid: bool, changes: &Controls) -> (Actions, Bindings) {
    let mut actions = Actions::new();
    for f in TABLE.iter().filter(|f| !f.names.is_empty()) {
        if let Some(id) = f.id.strip_prefix("match.") {
            actions.add(Context::Match, "all", id, id, Use::Press);
        }
    }
    let mut none = Bindings::new(profile, &actions);
    for i in actions.list().iter().filter(|i| i.context == Context::Match) {
        none.set(i.context, i.action, &[]);
    }
    if solid {
        none.set(Context::Match, Action::TurnMap, &read("DragMiddle"));
    }
    let mut b = none.clone();
    apply(&mut b, &none, &actions, layout, &|_| false);
    let mut b = b.as_defaults();
    changes.apply_common(&mut b, &actions);
    (actions, b)
}

/// Gives a game the keys of the table, as far as `layout` wants that. `original`: what it has
/// without any key that the original does not have.
fn apply(b: &mut Bindings, original: &Bindings, actions: &Actions, layout: Layout, off: &dyn Fn(&ActionInfo) -> bool) {
    if layout.same {
        same(b, original, actions, off);
    }
    if layout.wasd && !b.profile().keyboard_alone {
        wasd(b, actions);
    }
}

fn same(b: &mut Bindings, original: &Bindings, actions: &Actions, off: &dyn Fn(&ActionInfo) -> bool) {
    let labels = Labels::default();
    let is_key = |c: &Chord| Slot::of(c) == Slot::KeysAndMouse;
    let here = || actions.list().iter().filter(|i| matches!(i.context, Context::Match | Context::Global));
    let keys_of = |i: (Context, Action)| original.chords(i.0, i.1).iter().copied().filter(is_key).collect::<Vec<_>>();
    let (mut set, mut kept) = (Vec::new(), Vec::new());
    let own = |i: &&ActionInfo| of(&i.id).is_some_and(|f| f.kept) && !off(i);
    let theirs: Vec<Chord> = here().filter(own).flat_map(|i| keys_of((i.context, i.action))).collect();
    for i in here() {
        let Some(f) = of(&i.id) else { continue };
        let place = (i.context, i.action);
        let mut chords = if off(i) { Vec::new() } else { f.chords(b.profile()) };
        if f.kept && !off(i) {
            kept.push(place);
        }
        // (without the option for them there are only keys for what the original has a key for)
        if !b.profile().extras && keys_of(place).is_empty() && i.action != Action::Report {
            chords.retain(|c| !is_key(c));
        }
        chords.retain(|c| !theirs.contains(c));
        b.set(place.0, place.1, &chords);
        set.push(place);
    }
    // what only one game has gives way
    for i in here().filter(|i| !set.contains(&(i.context, i.action))) {
        let mut chords = b.chords(i.context, i.action).to_vec();
        let taken = |c: &Chord| b.clashes(i.context, i.action, *c, &labels).iter().any(|x| x.clash == Clash::Same && set.contains(&x.other));
        chords.retain(|c| !taken(c) && !is_function(c.input));
        b.set(i.context, i.action, &chords);
    }
    // the original's keys, where they are free (a minute cannot be taken back: the key for it
    // does nothing else, not even where nobody can skip one)
    let minute = of("match.skip_minute").map_or_else(Vec::new, |f| read(f.keys));
    for &(context, action) in &set {
        let mut chords = b.chords(context, action).to_vec();
        // (the way to the game menu is Escape also where nothing else has it)
        if chords.iter().any(is_key) || kept.contains(&(context, action)) || action == Action::GameMenu {
            let written = |c: &Chord| c.label(&labels, PadKind::default());
            // (the F keys mean the same in every game, or nothing)
            for c in keys_of((context, action)).into_iter().filter(|c| !is_function(c.input)) {
                if b.clashes(context, action, c, &labels).is_empty() && !minute.contains(&c) && !chords.iter().any(|x| written(x) == written(&c)) {
                    chords.push(c);
                }
            }
            b.set(context, action, &chords);
        }
    }
    // and what is free now
    for i in here().filter(|i| b.profile().extras && set.contains(&(i.context, i.action))).collect::<Vec<_>>() {
        for c in of(&i.id).map_or_else(Vec::new, |f| read(f.also)) {
            if b.chords(i.context, i.action).iter().any(is_key) && b.clashes(i.context, i.action, c, &labels).is_empty() {
                b.add(i.context, i.action, c);
            }
        }
    }
}

/// One of the keys F1 to F12.
fn is_function(input: Input) -> bool {
    use Key::*;
    matches!(input, Input::Key(F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12))
}

/// What has only an F key in some original, and none in the layout of all games: whoever wants one gives it one.
pub const WITHOUT: [&str; 12] = [
    "match.game_menu", "match.relation_colours", "match.team_chat", "match.s2_bar", "match.s3_bar", "match.s4_players", "match.wl_players", "match.s4_clock",
    "match.s3_panel_small", "match.s3_panel_medium", "match.s3_panel_large", "match.s2_keyboard",
];

/// The key of a letter that moves the map, by its place or by what is written on it.
fn moves(input: Input) -> Option<Action> {
    Some(match input {
        Input::Key(Key::KeyW) | Input::Char('w') => Action::ScrollUp,
        Input::Key(Key::KeyA) | Input::Char('a') => Action::ScrollLeft,
        Input::Key(Key::KeyS) | Input::Char('s') => Action::ScrollDown,
        Input::Key(Key::KeyD) | Input::Char('d') => Action::ScrollRight,
        _ => return None,
    })
}

fn wasd(b: &mut Bindings, actions: &Actions) {
    for i in actions.list().iter().filter(|i| i.context == Context::Match) {
        let mut chords = b.chords(i.context, i.action).to_vec();
        for c in chords.iter_mut().filter(|c| c.mods == Mods::NONE && moves(c.input).is_some()) {
            c.mods = Mods::SHIFT;
        }
        for key in [Key::KeyW, Key::KeyA, Key::KeyS, Key::KeyD].map(Input::Key) {
            if moves(key) == Some(i.action) && chords.iter().any(|c| Slot::of(c) == Slot::KeysAndMouse) {
                chords.push(Chord::new(key));
            }
        }
        b.set(i.context, i.action, &chords);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_can_be_read_and_has_its_own_name() {
        let mut names = std::collections::BTreeSet::new();
        for f in TABLE {
            for list in [f.keys, f.also, f.alone.unwrap_or(""), f.pads[0], f.pads[1]] {
                assert!(list.is_empty() || Chord::parse_list(list).is_some_and(|c| !c.is_empty()), "{}: {list}", f.id);
            }
            assert!(names.insert(f.id), "{} twice", f.id);
            for &name in f.names.iter().filter(|n| **n != f.id) {
                assert!(names.insert(name), "{name} twice");
            }
        }
    }

    /// The games that have it: those whose own names it has, or any.
    fn games(f: &Function) -> Vec<&str> {
        // (III and IV have no list of messages, so N is free there for the next place)
        if f.id == "match.messages" {
            return vec!["s2", "wl"];
        }
        // (with our interface of IV this takes the place of the help, which is not there then)
        if f.id == "match.s4_report" {
            return Vec::new();
        }
        let own = |n: &'static str| ["s2", "s3", "s4", "wl"].into_iter().find(|g| n[6..].starts_with(&format!("{g}_")));
        let all: Vec<_> = f.names().iter().map(|n| own(n)).collect();
        if all.contains(&None) { vec!["s2", "s3", "s4", "wl"] } else { all.into_iter().flatten().collect() }
    }

    /// (Buttons are fewer: some do one thing in the one game, and another in the other.)
    #[test]
    fn no_game_has_a_key_twice() {
        for p in [false, true].map(|keyboard_alone| Profile { keyboard_alone, ..Profile::new(crate::defaults::Game::S3) }) {
            for (n, a) in TABLE.iter().enumerate() {
                for b in TABLE[n + 1..].iter().filter(|b| games(a).iter().any(|g| games(b).contains(g))) {
                    let twice = |c: &Chord| !c.input.is_pad() && b.chords(p).contains(c);
                    assert_eq!(a.chords(p).into_iter().find(twice), None, "{} and {}", a.id, b.id);
                }
            }
        }
    }
}
