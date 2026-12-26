// SPDX-License-Identifier: GPL-3.0-or-later

//! The table of all options.
//!
//! Every option is made with [`local`], [`personal`] or [`rule`]: a new one has to be put in
//! one of them. When in doubt, `rule`. The three numbers at the end are its
//! values in Vanilla (always 0, the original), Classic and Modern; what
//! these presets stand for is in `AGENTS.md`.
//!
//! An option names the games in which it does something; what belongs to the
//! engine itself (the window, replays, the lobby) has `ALL`.

use crate::{Amount, Category, Game, Kind, Opt, Scope, Unit, Word};
use Category as C;
use Game::{S1, S2, S3, S4, Widelands};

const ALL: &[Game] = &Game::ALL;

/// An option only for this player (display, interface, tools that change
/// nothing for the others).
const fn local(key: &'static str, cat: Category, games: &'static [Game], kind: Kind, presets: [i32; 3]) -> Opt {
    Opt { key, old: &[], cat, scope: Scope::Local, kind, games, presets, personal: false }
}

/// The same, but a matter of the screen or of the person, see [`Opt::personal`].
const fn personal(key: &'static str, cat: Category, games: &'static [Game], kind: Kind, presets: [i32; 3]) -> Opt {
    Opt { personal: true, ..local(key, cat, games, kind, presets) }
}

/// An option every player of a network game must share: the host's value
/// applies to everyone.
const fn rule(key: &'static str, cat: Category, games: &'static [Game], kind: Kind, presets: [i32; 3]) -> Opt {
    Opt { key, old: &[], cat, scope: Scope::Rule, kind, games, presets, personal: false }
}

const fn global(key: &'static str, kind: Kind) -> Opt {
    Opt { key, old: &[], cat: C::General, scope: Scope::Global, kind, games: ALL, presets: [0; 3], personal: false }
}

const fn amount(unit: Unit, original: i32, (min, max): (i32, i32), step: i32) -> Kind {
    Kind::Amount(Amount { original, min, max, step, unit })
}

/// The options that work, but are still being tried out. Without the option `experimental` nobody is
/// offered them, and a new match does not have them.
pub const EXPERIMENTAL: [&str; 2] = ["dark_tribe", "more_tribes"];

/// Agreed for a match like its other rules, but chosen for each of them anew and seen on their own: a match
/// with an hour of peace still has the rules of its preset.
pub const BESIDE: [&str; 9] =
    ["start_kind", "start_choose", "start_time", "start_apart", "start_secret", "repeat_map", "peace_time", "same_tribes", "more_tribes"];

/// The first word of choices that name the other values only.
const ORIGINAL: Word = ("original", "opt-original");

/// What mines do; the same for all four.
const MINES: Kind = Kind::Choice(&[
    ORIGINAL,
    ("endless", "opt-mines-endless"),
    ("slow", "opt-mines-slow"),
    ("everywhere", "opt-mines-everywhere"),
    ("half-longer", "opt-mines-half-longer"),
    ("2x", "opt-mines-2x"),
    ("3x", "opt-mines-3x"),
    ("4x", "opt-mines-4x"),
]);

/// What captured military buildings do with coins or armour.
const CAPTURED: Kind = Kind::Choice(&[ORIGINAL, ("on", "opt-captured-on"), ("off", "opt-captured-off")]);

/// When the panel asks before it pulls a building down. The first: as the original does.
const ASK_CRUSH: Kind = Kind::Choice(&[
    ("always", "opt-ask-always"),
    ("twice", "opt-ask-twice"),
    ("last", "opt-ask-last"),
    ("never", "opt-ask-never"),
]);

/// With how many goods a new match begins until somebody chooses. The first: as its map says, which
/// is what the original does.
const USUAL_GOODS: Kind = Kind::Choice(&[
    ("map", "opt-usual-goods-map"),
    ("few", "opt-usual-goods-few"),
    ("medium", "opt-usual-goods-medium"),
    ("many", "opt-usual-goods-many"),
]);

/// Name and explanation of a button in one box. The first: as the original shows them.
const EXPLAIN: Kind = Kind::Choice(&[ORIGINAL, ("frame", "opt-explain-beside-frame"), ("line", "opt-explain-beside-line")]);

/// The mouse pointer while the map is dragged. The first: what that original shows, which is a sign
/// of its own in some.
const DRAG_POINTER: Kind = Kind::Choice(&[ORIGINAL, ("hidden", "opt-drag-hides-pointer-hidden"), ("stays", "opt-drag-hides-pointer-stays")]);

/// Whose pictures are drawn. A game that has none of these shows its own.
const LOOK: Kind =
    Kind::Choice(&[ORIGINAL, ("s4", "opt-look-s4"), ("s3", "opt-look-s3"), ("s2", "opt-look-s2")]);

/// Who shows a people of Settlers I or II or a tribe of Widelands. The first: whoever fits it in
/// the pictures that are chosen, which is itself in those of its own game.
const PEOPLE: Kind = Kind::Choice(&[
    ("fits", "opt-look-fits"),
    ("s4-romans", "opt-look-s4-romans"),
    ("s4-vikings", "opt-look-s4-vikings"),
    ("s4-mayans", "opt-look-s4-mayans"),
    ("s4-dark", "opt-look-s4-dark"),
    ("s4-trojans", "opt-look-s4-trojans"),
    ("s3-romans", "opt-look-s3-romans"),
    ("s3-egyptians", "opt-look-s3-egyptians"),
    ("s3-asians", "opt-look-s3-asians"),
    ("s3-amazons", "opt-look-s3-amazons"),
    ("s2-romans", "opt-look-s2-romans"),
    ("s2-vikings", "opt-look-s2-vikings"),
    ("s2-japanese", "opt-look-s2-japanese"),
    ("s2-nubians", "opt-look-s2-nubians"),
]);

/// The peoples behind the values of [`PEOPLE`] from 1 on, by their numbers in their games.
const PEOPLES: [(Game, u8); 13] = [
    (S4, 0),
    (S4, 1),
    (S4, 2),
    (S4, 3),
    (S4, 4),
    (S3, 0),
    (S3, 1),
    (S3, 2),
    (S3, 3),
    (S2, 0),
    (S2, 1),
    (S2, 2),
    (S2, 3),
];

impl Opt {
    /// The people that a value of this option names: a game and its number there. `None`: the
    /// value, or the whole option, is about something else.
    pub fn people(&self, value: i32) -> Option<(Game, u8)> {
        (self.kind == PEOPLE).then(|| PEOPLES.get(usize::try_from(value).ok()?.checked_sub(1)?).copied())?
    }
}

/// Every option, in the order of the settings screen.
pub const OPTIONS: &[Opt] = &[
    global("language", Kind::Language),
    global("fullscreen", Kind::Switch),
    // how large everything on the pages is: a matter of this screen and of somebody's eyes
    global("menu_size", Kind::Choice(&[("small", "opt-size-small"), ("normal", "opt-size-normal"), ("large", "opt-size-large"), ("largest", "opt-size-largest")])),
    // whether things are explained or only named: the same switch in the menus and in Settlers IV
    global("long_help", Kind::Switch),
    global("fx_volume", Kind::Volume),
    global("music_volume", Kind::Volume),
    global("work_volume", Kind::Volume),
    Opt { games: &[S4], ..global("own_music", Kind::Switch) },
    global("controller", Kind::Switch),
    // (in the order of the numbers in the file of the settings, where the first two were a switch)
    global("auto_updates", Kind::Choice(&[("off", "opt-updates-off"), ("before", "opt-updates-before"), ("beside", "opt-updates-beside"), ("ask", "opt-updates-ask")])),
    // which of them: those for everybody, or also those that are made to be tried
    global("test_versions", Kind::Choice(&[("finished", "opt-test-versions-finished"), ("test", "opt-test-versions-test")])),
    global("desktop_entry", Kind::Switch),
    global("show_changelog", Kind::Switch),
    global("crash_reports", Kind::Switch),
    global("offer_warpzone", Kind::Switch),
    global("join_copies", Kind::Switch),
    // whose main menu: with the original one only Settlers IV can be started
    personal(
        "menu",
        C::Interface,
        ALL,
        Kind::Choice(&[
            ORIGINAL,
            ("living", "opt-menu-living"),
            ("storybook", "opt-menu-storybook"),
            ("toybox", "opt-menu-toybox"),
            ("village", "opt-menu-village"),
            ("oak", "opt-menu-oak"),
            ("stone", "opt-menu-stone"),
        ]),
        [0, 4, 4],
    ),
    // the menu of one original game also has what the others have (of this machine, so that nobody
    // needs a preset of their own to have friends over)
    global("guests", Kind::Switch),
    // what is still being tried out is offered nowhere until somebody asks for it, whatever their
    // preset, see `EXPERIMENTAL`
    global("experimental", Kind::Switch),
    // … and has few entries, all campaigns behind one button and all maps in one list, not everything
    // where that game had it
    personal("menus_tidy", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // … and is drawn by us, alike for all games, not cut out of its files
    personal("menus_drawn", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // (it was a switch: "on" is the first of them)
    personal(
        "menu_match",
        C::Interface,
        ALL,
        Kind::Choice(&[("off", "opt-menu-match-off"), ("still", "opt-menu-match-still"), ("moving", "opt-menu-match-moving")]),
        [0, 1, 1],
    ),
    // of the menus that are a painted scene
    personal(
        "menu_hour",
        C::Interface,
        ALL,
        Kind::Choice(&[("day", "opt-menu-hour-day"), ("clock", "opt-menu-hour-clock"), ("evening", "opt-menu-hour-evening")]),
        [0, 1, 1],
    ),
    personal("resizable_window", C::Display, ALL, Kind::Switch, [0, 1, 1]),
    personal("fullscreen_key", C::Display, ALL, Kind::Switch, [1, 1, 1]),
    personal(
        "frame_limit",
        C::Display,
        ALL,
        Kind::Choice(&[
            ("screen", "opt-frame-limit-screen"),
            ("30", "opt-frame-limit-30"),
            ("60", "opt-frame-limit-60"),
            ("120", "opt-frame-limit-120"),
        ]),
        [0, 0, 0],
    ),
    personal(
        "hd_graphics",
        C::Display,
        ALL,
        Kind::Choice(&[("off", "opt-hd-graphics-off"), ("small", "opt-hd-graphics-small"), ("full", "opt-hd-graphics-full")]),
        [0, 2, 2],
    ),
    personal(
        "hd_ground",
        C::Display,
        &[S4],
        Kind::Choice(&[
            ("off", "opt-hd-ground-off"),
            ("map", "opt-hd-ground-map"),
            ("lava", "opt-hd-ground-lava"),
            ("snow", "opt-hd-ground-snow"),
        ]),
        [0, 0, 1],
    ),
    // what the player has handed over: other ground for II, winter for III
    local("graphics_packs", C::Display, &[S2, S3], Kind::Switch, [0, 0, 1]),
    // only seen, of the installation's own two sets
    local(
        "ground_set",
        C::Display,
        &[S4],
        Kind::Choice(&[("map", "opt-ground-set-map"), ("first", "opt-ground-set-first"), ("new-world", "opt-ground-set-new-world")]),
        [0, 0, 0],
    ),
    local("look_buildings", C::Display, &[S1, S2, S3, Widelands], LOOK, [0, 0, 0]),
    local("look_settlers", C::Display, &[S1, S2, S3, Widelands], LOOK, [0, 0, 0]),
    local("look_goods", C::Display, &[S1, S2, S3, Widelands], LOOK, [0, 0, 0]),
    local("look_nature", C::Display, &[S1, S2, S3, Widelands], LOOK, [0, 0, 0]),
    local("look_ground", C::Display, &[S1, S2, S3, Widelands], LOOK, [0, 0, 0]),
    local("look_first", C::Display, &[S1], PEOPLE, [0, 0, 0]),
    local("look_romans", C::Display, &[S2], PEOPLE, [0, 0, 0]),
    local("look_vikings", C::Display, &[S2], PEOPLE, [0, 0, 0]),
    local("look_japanese", C::Display, &[S2], PEOPLE, [0, 0, 0]),
    local("look_nubians", C::Display, &[S2], PEOPLE, [0, 0, 0]),
    local("look_barbarians", C::Display, &[Widelands], PEOPLE, [0, 0, 0]),
    local("look_empire", C::Display, &[Widelands], PEOPLE, [0, 0, 0]),
    local("look_atlanteans", C::Display, &[Widelands], PEOPLE, [0, 0, 0]),
    local("look_frisians", C::Display, &[Widelands], PEOPLE, [0, 0, 0]),
    local("look_amazons", C::Display, &[Widelands], PEOPLE, [0, 0, 0]),
    local("look_tribes", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("s3", "opt-look-s3")]), [0, 0, 0]),
    local("look_switch", C::Display, &[S1, S2, S3, S4, Widelands], Kind::Switch, [0, 1, 1]),
    local("national_catapults", C::Display, &[S2], Kind::Switch, [0, 0, 1]),
    local("smooth_pixels", C::Display, &[S1, S2, Widelands], Kind::Switch, [0, 0, 0]),
    local(
        "sharpen",
        C::Display,
        ALL,
        Kind::Choice(&[
            ("off", "opt-sharpen-off"),
            ("light", "opt-sharpen-light"),
            ("strong", "opt-sharpen-strong"),
            // as much as they get in the original
            ("hd", "opt-sharpen-hd"),
            ("hd-strong", "opt-sharpen-hd-strong"),
        ]),
        // (strong is too much for the small pictures of the older games)
        [0, 3, 4],
    ),
    local("soft_fog", C::Display, &[S2], Kind::Switch, [0, 0, 1]),
    local("stones_in_fog", C::Display, &[S4], Kind::Switch, [0, 0, 0]),
    local("free_zoom", C::Display, ALL, Kind::Switch, [0, 1, 1]),
    // (those of the other games know nothing else)
    local("zoom_to_pointer", C::Display, &[S4], Kind::Switch, [0, 1, 1]),
    local("match_settings", C::Interface, &[S1, S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("chains_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("match_statistics", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("help_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // (before there was a third way, 0 and 1 were off and on)
    local("explain_beside", C::Interface, &[S4], EXPLAIN, [0, 2, 2]),
    local("report_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    personal("touch_buttons", C::Interface, &[S1, S2, S4, Widelands], Kind::Switch, [0, 1, 1]),
    local("replays", C::Interface, ALL, Kind::Switch, [0, 0, 1]),
    local(
        "repeat_build",
        C::Interface,
        &[S4],
        Kind::Choice(&[("off", "sp-off"), ("shift", "opt-repeat-build-shift"), ("always", "opt-repeat-build-always")]),
        [0, 1, 1],
    ),
    local("map_search", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // (the page with the collections of maps that players have put on the web)
    local("community_maps", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("destination_list", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("save_name", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("save_page", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local(
        "autosave_copies",
        C::Interface,
        ALL,
        Kind::Choice(&[
            ("one", "opt-autosave-copies-one"),
            ("three", "opt-autosave-copies-three"),
            ("five", "opt-autosave-copies-five"),
            ("ten", "opt-autosave-copies-ten"),
        ]),
        [0, 1, 2],
    ),
    local("save_folders", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // (of another build on the same machine)
    local("save_builds", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("vehicle_details", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("keys", C::Interface, ALL, Kind::Choice(&[ORIGINAL, ("same", "opt-keys-same")]), [0, 1, 1]),
    local("wasd_scroll", C::Interface, ALL, Kind::Switch, [0, 0, 0]),
    local("window_comfort", C::Interface, &[S1, S2, S3], Kind::Switch, [0, 1, 1]),
    local("quick_orders", C::Interface, &[S1, S2], Kind::Switch, [0, 1, 1]),
    local("road_preview", C::Interface, &[S1, S2], Kind::Switch, [0, 0, 1]),
    local(
        "building_places",
        C::Interface,
        &[S1, S2, Widelands],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("touch", "opt-building-places-touch"),
            ("always", "opt-building-places-always"),
        ]),
        [0, 1, 1],
    ),
    local(
        "place_colours",
        C::Interface,
        &[S3, S4],
        Kind::Choice(&[ORIGINAL, ("clear", "opt-place-colours-clear"), ("blind", "opt-place-colours-blind")]),
        [0, 0, 0],
    ),
    // (with the usual colours it begins at nine players)
    local(
        "player_numbers",
        C::Interface,
        ALL,
        Kind::Choice(&[
            ("off", "sp-off"),
            ("alike", "opt-player-numbers-alike"),
            ("always", "opt-player-numbers-always"),
        ]),
        [0, 1, 1],
    ),
    // (a switch in older files: on is the time)
    local(
        "clock",
        C::Interface,
        ALL,
        Kind::Choice(&[("off", "sp-off"), ("time", "opt-clock-time"), ("all", "opt-clock-all")]),
        [0, 1, 2],
    ),
    local("counters", C::Interface, &[S3, S4], Kind::Switch, [0, 0, 0]),
    // (a switch in older files: on is the block of numbers and groups)
    local(
        "side_block",
        C::Interface,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("numbers", "opt-side-block-numbers"), ("nothing", "opt-side-block-nothing")]),
        [0, 0, 2],
    ),
    local("second_view", C::Interface, &[S4], Kind::Choice(&[ORIGINAL, ("off", "sp-off")]), [0, 0, 1]),
    local("to_the_edges", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local(
        "message_list",
        C::Interface,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("time", "opt-message-list-time"), ("apart", "opt-message-list-apart")]),
        [0, 1, 2],
    ),
    local("chat_see_through", C::Interface, &[S4], Kind::Switch, [0, 0, 0]),
    local("ware_pages", C::Interface, &[S4], Kind::Switch, [0, 0, 0]),
    local(
        "house_signs",
        C::Interface,
        &[S3, S4],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("important", "opt-house-signs-important"),
            ("all", "opt-house-signs-all"),
        ]),
        [0, 0, 1],
    ),
    local("house_damage", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local(
        "ranges",
        C::Interface,
        &[S3, S4],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("towers", "opt-ranges-towers"),
            ("soldiers", "opt-ranges-soldiers"),
        ]),
        [0, 0, 0],
    ),
    local(
        "work_area",
        C::Interface,
        &[S4],
        Kind::Choice(&[("choosing", "opt-work-area-choosing"), ("off", "sp-off"), ("chosen", "opt-work-area-chosen")]),
        [0, 0, 0],
    ),
    // (the original forgot the button: what is set at the building site counts for good)
    local("healer_area", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("many_houses", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("take_back", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("copy_orders", C::Interface, &[S4], Kind::Switch, [0, 0, 0]),
    local("unit_finder", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("wounded_share", C::Interface, &[S4], amount(Unit::Percent, 50, (5, 95), 5), [0, 0, 0]),
    local("box_first", C::Interface, &[S4], Kind::Choice(&[ORIGINAL, ("soldiers", "opt-box-first-soldiers"), ("many", "opt-box-first-many")]), [0, 0, 0]),
    local("attack_marks", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("signals", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("map_drawing", C::Interface, ALL, Kind::Switch, [0, 0, 1]),
    // (without the HD graphics `best` is as `ours` and `hd` as `original`)
    local(
        "pointer",
        C::Interface,
        ALL,
        Kind::Choice(&[ORIGINAL, ("ours", "opt-pointer-ours"), ("best", "opt-pointer-best"), ("hd", "opt-pointer-hd")]),
        [0, 3, 2],
    ),
    // (the matches of the other games always do it themselves)
    personal(
        "own_pointer",
        C::Interface,
        ALL,
        Kind::Choice(&[("remote", "opt-own-pointer-remote"), ("on", "opt-ask-always"), ("off", "opt-ask-never")]),
        [0, 0, 0],
    ),
    personal("pointer_size", C::Interface, ALL, amount(Unit::Percent, 100, (100, 400), 50), [0, 0, 0]),
    local("building_ranges", C::Interface, &[S2], Kind::Switch, [0, 0, 1]),
    local(
        "military_aid",
        C::Interface,
        &[S2],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("building", "opt-military-aid-building"),
            ("attack", "opt-military-aid-attack"),
        ]),
        [0, 0, 1],
    ),
    local("soldier_health", C::Interface, &[S2], Kind::Switch, [0, 0, 1]),
    local("computer_thoughts", C::Interface, &[S2], Kind::Switch, [0, 0, 0]),
    // (the original shows both; until 26 December 2026 a switch: off = only the dots)
    local(
        "site_houses",
        C::Interface,
        &[S3],
        Kind::Choice(&[("dots", "opt-site-houses-dots"), ("both", "opt-site-houses-both"), ("houses", "opt-site-houses-only")]),
        [1, 1, 1],
    ),
    local("placement_preview", C::Interface, &[S3, S4], Kind::Switch, [0, 0, 1]),
    local("near_work", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("map_marks", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // (the other games do that anyway)
    local("map_middle", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local(
        "panel_map",
        C::Interface,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("larger", "opt-panel-map-larger"), ("double", "opt-panel-map-double")]),
        [0, 0, 0],
    ),
    personal("panel_size", C::Interface, ALL, amount(Unit::Percent, 100, (75, 200), 25), [0, 0, 0]),
    local("large_map", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("live_map", C::Interface, &[S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("menu_names", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("fifty_at_once", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("ask_crush", C::Interface, &[S4], ASK_CRUSH, [0, 0, 1]),
    local("more_keys", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("held_help", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("order_ring", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("order_routes", C::Interface, &[S3, S4], Kind::Switch, [0, 0, 0]),
    local("workshop_reasons", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("army_ranks", C::Interface, &[S3], Kind::Switch, [0, 1, 1]),
    local("explain_refusals", C::Interface, &[S1, S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("edge_scroll", C::Interface, &[S1, S2], Kind::Switch, [0, 0, 1]),
    local("drag_land", C::Interface, ALL, Kind::Switch, [0, 0, 0]),
    // (before there was a third way, 0 and 1 were off and on)
    local("drag_hides_pointer", C::Interface, ALL, DRAG_POINTER, [0, 2, 2]),
    local("editor_mouse", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local(
        "side_columns",
        C::Interface,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("click", "opt-side-columns-click"), ("open", "opt-side-columns-open")]),
        [0, 2, 2],
    ),
    local("message_kinds", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // how strong each computer player is, and nothing to write with where nobody reads
    local("players_page", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // the panel's bars glide and show parts of a pixel; the strength says what it is made of
    local("fine_bars", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("pad_strategy", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("button_hints", C::Interface, &[S1, S2, S3], Kind::Switch, [0, 1, 1]),
    local("rumble", C::Interface, &[S1, S2, S3], Kind::Switch, [0, 1, 1]),
    local("stereo_effects", C::Interface, &[S1, S2], Kind::Switch, [0, 0, 1]),
    local("few_equal_sounds", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // (how people see these, and that III has no Transport+: `ROWS`)
    rule(
        "transport_order",
        C::Gameplay,
        &[S3, S4],
        Kind::Choice(&[
            ("original", "opt-transport-order-original"),
            ("balanced", "opt-transport-order-balanced"),
            ("plus", "opt-transport-order-plus"),
        ]),
        [0, 2, 1],
    ),
    // (where the original's memory ended; nobody has met such an end in the others)
    rule(
        "settler_limit",
        C::Gameplay,
        &[S1, S4],
        Kind::Choice(&[
            ("original", "opt-settler-limit-original"),
            ("double", "opt-settler-limit-double"),
            ("quadruple", "opt-settler-limit-quadruple"),
            ("none", "opt-settler-limit-none"),
        ]),
        [0, 3, 3],
    ),
    rule("big_selection", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("make_way", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("sturdy_computers", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    // (only of such computer players)
    rule("computer_towers", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("computer_pioneers", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("computer_provoked", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    // (a tribe more to choose: nothing changes for whoever does not)
    rule("dark_tribe", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("archers_retreat", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("leader_for_all", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("signs_stay", C::Gameplay, &[S3, S4], Kind::Switch, [0, 0, 1]),
    rule(
        "sign_room",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("close", "opt-sign-room-close"), ("far", "opt-sign-room-far")]),
        // (close, as they stay there)
        [0, 0, 1],
    ),
    // (network games: whoever plays alone can always use them, as in the originals)
    rule("cheats", C::Gameplay, ALL, Kind::Switch, [0, 0, 0]),
    rule("blow_counts", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("trade_both_ways", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("market_room", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("trade_call_back", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("trade_first", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
    rule("small_repairs", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("sites_first", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("site_settings", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("tool_line", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("pioneer_ways", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("pioneers_allies", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
    rule(
        "tools_left",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("house", "opt-tools-left-house"), ("death", "opt-tools-left-death")]),
        [0, 0, 0],
    ),
    rule("priests_place", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("healed_leave", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("houses_heal", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
    // (only maps that need it notice)
    rule("united_scripts", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    local("game_speed", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("turn_back", C::Gameplay, ALL, Kind::Switch, [0, 0, 1]),
    local("after_match", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("leave_asks", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("cheats_ask", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    rule("first_fog", C::Gameplay, &[S1], Kind::Switch, [0, 0, 0]),
    rule("first_pace", C::Gameplay, &[S1], Kind::Choice(&[ORIGINAL, ("quick", "opt-first-pace-quick")]), [0, 0, 0]),
    rule("pace", C::Gameplay, &[S2], Kind::Choice(&[ORIGINAL, ("roots", "opt-pace-roots")]), [0, 0, 0]),
    // (tribes to choose besides the game's own: nothing changes for whoever does not)
    rule("more_tribes", C::Gameplay, &[S3, S4], Kind::Switch, [0, 0, 1]),
    // (something to set for each player: nothing changes for whoever does not)
    rule("handicap", C::Gameplay, &[S3, S4], Kind::Switch, [0, 0, 0]),
    rule("open_map", C::Gameplay, &[S2, S3], Kind::Switch, [0, 0, 0]),
    // (what people agree on before a match: the original's rules in every preset)
    rule("peaceful", C::Gameplay, &[S1, S2, S3, S4], Kind::Switch, [0, 0, 0]),
    rule(
        "peace_time",
        C::Gameplay,
        &[S1, S2, S3, S4],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("10", "opt-peace-time-10"),
            ("15", "opt-economy-match-15"),
            ("20", "opt-peace-time-20"),
            ("30", "opt-economy-match-30"),
            ("45", "opt-peace-time-45"),
            ("60", "opt-economy-match-60"),
            ("90", "opt-economy-match-90"),
            ("120", "opt-economy-match-120"),
            ("180", "opt-economy-match-180"),
        ]),
        [0, 0, 0],
    ),
    rule("peace_axis", C::Gameplay, &[S3, S4], Kind::Switch, [0, 0, 0]),
    // (only what a new match proposes: the match has it in `peace_time`)
    local("random_peace", C::Gameplay, &[S1, S2, S3, S4], Kind::Switch, [0, 0, 1]),
    // (and so does this: the match has them in its setup)
    local("usual_goods", C::Gameplay, &[S4], USUAL_GOODS, [0, 3, 3]),
    rule("no_defeat", C::Gameplay, &[S3], Kind::Switch, [0, 0, 0]),
    rule("quick_steps", C::Gameplay, &[S3], Kind::Switch, [0, 0, 0]),
    rule("treaties", C::Gameplay, &[S1, S2, S3], Kind::Switch, [0, 0, 0]),
    // the balancing of another remake, as the base of the numbers people change
    rule("mono_economy", C::Gameplay, &[S3], Kind::Switch, [0, 0, 0]),
    rule("mono_military", C::Gameplay, &[S3], Kind::Switch, [0, 0, 0]),
    rule("fast_trails", C::Gameplay, &[S3], Kind::Switch, [0, 0, 0]),
    // (ways to win a free match; a mission has its own)
    rule(
        "goal",
        C::Gameplay,
        &[S3, S4],
        Kind::Choice(&[
            ("usual", "opt-goal-usual"),
            ("territorial-lord", "opt-goal-territorial-lord"),
            ("territorial-time", "opt-goal-territorial-time"),
            ("collectors", "opt-goal-collectors"),
            ("most-settlers", "opt-goal-most-settlers"),
            ("last-soldier", "opt-goal-last-soldier"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "goal_time",
        C::Gameplay,
        &[S3, S4],
        Kind::Choice(&[
            ("120", "opt-economy-match-120"),
            ("30", "opt-economy-match-30"),
            ("60", "opt-economy-match-60"),
            ("90", "opt-economy-match-90"),
            ("180", "opt-economy-match-180"),
            ("240", "opt-economy-match-240"),
            ("360", "opt-goal-time-360"),
            ("480", "opt-economy-match-480"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "economy_match",
        C::Gameplay,
        &[S2],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("endless", "opt-economy-match-endless"),
            ("15", "opt-economy-match-15"),
            ("30", "opt-economy-match-30"),
            ("60", "opt-economy-match-60"),
            ("90", "opt-economy-match-90"),
            ("120", "opt-economy-match-120"),
            ("150", "opt-economy-match-150"),
            ("180", "opt-economy-match-180"),
            ("240", "opt-economy-match-240"),
            ("480", "opt-economy-match-480"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "statistics_of_others",
        C::Gameplay,
        &[S2, S3, S4],
        Kind::Choice(&[
            ORIGINAL,
            ("allies", "opt-statistics-of-others-allies"),
            ("nobody", "opt-statistics-of-others-nobody"),
        ]),
        [0, 0, 0],
    ),
    rule("fire_duration", C::Gameplay, &[S1, S2], amount(Unit::Percent, 100, (5, 400), 25), [0, 0, 0]),
    // goods and raw materials
    rule("demolition_refund", C::Economy, &[S1, S2], amount(Unit::Percent, 0, (0, 100), 25), [0, 0, 0]),
    rule("emergency_refund", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 0]),
    rule(
        "well_water",
        C::Economy,
        &[S2],
        Kind::Choice(&[ORIGINAL, ("everywhere", "opt-well-water-everywhere"), ("exhaustible", "opt-well-water-exhaustible")]),
        [0, 0, 0],
    ),
    // (nothing changes until somebody sets a number)
    rule("stock_targets", C::Economy, &[S3, S4], Kind::Switch, [0, 0, 0]),
    // (only where somebody lives by the rules of Settlers III)
    rule("stone_mine", C::Economy, &[S4], Kind::Switch, [0, 0, 1]),
    // (only on maps of Settlers II)
    rule("mountain_stone", C::Economy, &[Widelands], Kind::Switch, [0, 1, 1]),
    rule("endless_fish", C::Economy, &[S1, S2, S3, S4], Kind::Switch, [0, 0, 0]),
    rule(
        "all_mines",
        C::Economy,
        &[S3, S4],
        Kind::Choice(&[
            ORIGINAL,
            ("sure", "opt-all-mines-sure"),
            ("endless", "opt-all-mines-endless"),
            ("both", "opt-all-mines-both"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "ground_stays",
        C::Economy,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("build", "opt-ground-stays-build"), ("all", "opt-ground-stays-all")]),
        [0, 0, 0],
    ),
    rule("granite_mines", C::Economy, &[S2], MINES, [0, 0, 0]),
    rule("coal_mines", C::Economy, &[S2], MINES, [0, 0, 0]),
    rule("iron_mines", C::Economy, &[S2], MINES, [0, 0, 0]),
    rule("gold_mines", C::Economy, &[S2], MINES, [0, 0, 0]),
    rule(
        "empty_mines",
        C::Economy,
        &[S2],
        Kind::Choice(&[
            ("nothing", "opt-empty-mines-nothing"),
            ("granite-25", "opt-empty-mines-granite-25"),
            ("granite-50", "opt-empty-mines-granite-50"),
            ("granite-100", "opt-empty-mines-granite-100"),
            ("lower", "opt-empty-mines-lower"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "gold_deposits",
        C::Economy,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("none", "opt-gold-deposits-none"),
            ("iron", "opt-gold-deposits-iron"),
            ("coal", "opt-gold-deposits-coal"),
            ("granite", "opt-gold-deposits-granite"),
        ]),
        [0, 0, 0],
    ),
    // work
    rule("idle_metalworks", C::Economy, &[S1, S2], Kind::Switch, [0, 1, 1]),
    rule("tool_ordering", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 1]),
    rule("build_order", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 1]),
    rule("cheap_weapons", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("demolish_exhausted", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 0]),
    rule("charburner", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("wine", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("leather", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("foresters_avoid_farms", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 1]),
    rule("foresters_avoid_harbors", C::Economy, &[S2], Kind::Switch, [0, 0, 1]),
    rule("foresters_avoid_granite", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 1]),
    rule("forester_range", C::Economy, &[S1, S2], amount(Unit::Fields, 6, (1, 24), 1), [0, 0, 0]),
    rule("woodcutter_range", C::Economy, &[S1, S2], amount(Unit::Fields, 6, (1, 24), 1), [0, 0, 0]),
    rule("stonemason_range", C::Economy, &[S1, S2], amount(Unit::Fields, 8, (1, 24), 2), [0, 0, 0]),
    rule("trees_per_animal", C::Economy, &[S2], amount(Unit::Pieces, 20, (1, 40), 1), [0, 0, 0]),
    rule("sign_duration", C::Economy, &[S1, S2], amount(Unit::Percent, 100, (100, 2000), 100), [0, 0, 300]),
    // roads and ships
    rule("donkey_roads", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("auto_flags", C::Economy, &[S1, S2], Kind::Switch, [0, 0, 0]),
    rule("trade", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule(
        "waterway_length",
        C::Economy,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("short", "opt-waterway-length-short"),
            ("long", "opt-waterway-length-long"),
            ("longer", "opt-waterway-length-longer"),
            ("very-long", "opt-waterway-length-very-long"),
            ("unlimited", "opt-waterway-length-unlimited"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "ship_speed",
        C::Economy,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("very-slow", "opt-ship-speed-very-slow"),
            ("slow", "opt-ship-speed-slow"),
            ("fast", "opt-ship-speed-fast"),
            ("very-fast", "opt-ship-speed-very-fast"),
        ]),
        [0, 0, 0],
    ),
    rule("more_harbors", C::Economy, &[S2], Kind::Switch, [0, 0, 0]),
    rule("exploration_scouts", C::Economy, &[S2], amount(Unit::Pieces, 3, (1, 20), 1), [0, 0, 0]),
    // soldiers
    rule(
        "highest_rank",
        C::Military,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("officer", "opt-highest-rank-officer"),
            ("sergeant", "opt-highest-rank-sergeant"),
            ("private-first-class", "opt-highest-rank-private-first-class"),
            ("private", "opt-highest-rank-private"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "rank_strength",
        C::Military,
        &[S2],
        Kind::Choice(&[ORIGINAL, ("large", "opt-rank-strength-large"), ("small", "opt-rank-strength-small")]),
        [0, 0, 0],
    ),
    rule("single_promotion", C::Military, &[S2], Kind::Switch, [0, 0, 0]),
    rule("battlefield_promotion", C::Military, &[S1, S2], Kind::Switch, [0, 0, 0]),
    rule("no_coins_at_first", C::Military, &[S2], Kind::Switch, [0, 0, 0]),
    rule("no_armor_at_first", C::Military, &[S2], Kind::Switch, [0, 0, 0]),
    rule("captured_coins", C::Military, &[S2], CAPTURED, [0, 0, 0]),
    rule("captured_armor", C::Military, &[S2], CAPTURED, [0, 0, 0]),
    rule(
        "military_control",
        C::Military,
        &[S2],
        Kind::Choice(&[ORIGINAL, ("send-home", "opt-military-control-send-home"), ("full", "opt-military-control-full")]),
        [0, 0, 0],
    ),
    // attack and defence
    rule(
        "defenders",
        C::Military,
        &[S2],
        Kind::Choice(&[ORIGINAL, ("fixed", "opt-defenders-fixed"), ("limit-return", "opt-defenders-limit-return")]),
        [0, 0, 0],
    ),
    rule(
        "demolition_ban",
        C::Military,
        &[S2],
        Kind::Choice(&[
            ("off", "sp-off"),
            ("attacked", "opt-demolition-ban-attacked"),
            ("near-border", "opt-demolition-ban-near-border"),
        ]),
        [0, 0, 0],
    ),
    rule(
        "sea_attacks",
        C::Military,
        &[S2],
        Kind::Choice(&[("off", "sp-off"), ("harbors-block", "opt-sea-attacks-harbors-block"), ("free", "opt-sea-attacks-free")]),
        [0, 0, 0],
    ),
    rule(
        "catapult_limit",
        C::Military,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("proportional", "opt-catapult-limit-proportional"),
            ("none", "opt-catapult-limit-none"),
            ("3", "opt-catapult-limit-3"),
            ("5", "opt-catapult-limit-5"),
            ("10", "opt-catapult-limit-10"),
            ("20", "opt-catapult-limit-20"),
            ("30", "opt-catapult-limit-30"),
        ]),
        [0, 0, 0],
    ),
    rule("catapults_hit_allies", C::Military, &[S2], Kind::Switch, [0, 0, 0]),
    rule("no_allied_push", C::Military, &[S2], Kind::Switch, [0, 0, 1]),
    rule("reachable_borders", C::Military, &[S2], Kind::Switch, [0, 0, 0]),
    rule(
        "stranded_soldiers",
        C::Military,
        &[S2],
        Kind::Choice(&[
            ORIGINAL,
            ("half", "opt-stranded-soldiers-half"),
            ("double", "opt-stranded-soldiers-double"),
            ("quadruple", "opt-stranded-soldiers-quadruple"),
        ]),
        [0, 0, 0],
    ),
    // where people begin: on the page of a match these are lines like the others, but the first of
    // them decides whether there is anything to choose
    rule(
        "start_kind",
        C::Multiplayer,
        ALL,
        Kind::Choice(&[("map", "opt-start-kind-map"), ("free", "opt-start-kind-free"), ("areas", "opt-start-kind-areas")]),
        [0, 0, 0],
    ),
    rule("start_choose", C::Multiplayer, ALL, Kind::Switch, [0, 0, 1]),
    rule(
        "start_time",
        C::Multiplayer,
        ALL,
        Kind::Choice(&[
            ("none", "opt-start-time-none"),
            ("30", "opt-start-time-30"),
            ("60", "opt-start-time-60"),
            ("90", "opt-start-time-90"),
            ("120", "opt-start-time-120"),
            ("180", "opt-start-time-180"),
            ("300", "opt-start-time-300"),
        ]),
        [0, 0, 4],
    ),
    rule("start_apart", C::Multiplayer, ALL, amount(Unit::Fields, 0, (0, 200), 5), [0, 0, 20]),
    rule("start_secret", C::Multiplayer, ALL, Kind::Switch, [0, 0, 0]),
    // (how often exactly is chosen on the page of a match)
    rule(
        "repeat_map",
        C::Multiplayer,
        ALL,
        Kind::Choice(&[("map", "opt-repeat-map-once"), ("needed", "opt-repeat-map-needed")]),
        [0, 0, 0],
    ),
    local("split_screen", C::Multiplayer, ALL, Kind::Switch, [0, 0, 0]),
    rule("match_speed", C::Multiplayer, ALL, amount(Unit::Percent, 100, (50, 400), 50), [0, 0, 0]),
    rule("host_speed", C::Multiplayer, &[S4], Kind::Switch, [0, 0, 1]),
    // (counts for the host, whose program says when orders are carried out)
    personal(
        "net_delay",
        C::Multiplayer,
        ALL,
        Kind::Choice(&[("auto", "opt-net-delay-auto"), ("300", "opt-net-delay-300"), ("600", "opt-net-delay-600"), ("1000", "opt-net-delay-1000")]),
        [0, 0, 0],
    ),
    rule("shared_tribes", C::Multiplayer, ALL, Kind::Switch, [0, 0, 1]),
    rule(
        "same_tribes",
        C::Multiplayer,
        ALL,
        Kind::Choice(&[
            ("free", "opt-same-tribes-free"),
            ("team", "opt-same-tribes-team"),
            ("all", "opt-same-tribes-all"),
            ("each", "opt-same-tribes-each"),
            ("mirrored", "opt-same-tribes-mirrored"),
        ]),
        [0, 0, 4],
    ),
    rule("allied_ferries", C::Multiplayer, &[S3, S4], Kind::Switch, [0, 0, 0]),
    rule(
        "giving_up",
        C::Multiplayer,
        &[S3, S4],
        Kind::Choice(&[
            ("stays", "opt-giving-up-stays"),
            ("free", "opt-giving-up-free"),
            ("ally", "opt-giving-up-ally"),
        ]),
        [0, 0, 0],
    ),
    rule("coop_campaign", C::Multiplayer, &[S4], Kind::Switch, [0, 0, 1]),
    local(
        "frame_log",
        C::Advanced,
        ALL,
        Kind::Choice(&[("off", "opt-frame-log-off"), ("auto", "opt-frame-log-auto"), ("on", "opt-frame-log-on")]),
        [0, 1, 1],
    ),
    personal(
        "hd_memory",
        C::Advanced,
        ALL,
        Kind::Choice(&[
            ("auto", "opt-hd-memory-auto"),
            ("128", "opt-hd-memory-128"),
            ("256", "opt-hd-memory-256"),
            ("512", "opt-hd-memory-512"),
            ("1024", "opt-hd-memory-1024"),
        ]),
        [0, 0, 0],
    ),
    // (the match is the same with any number)
    personal(
        "threads",
        C::Advanced,
        ALL,
        Kind::Choice(&[
            ("auto", "opt-threads-auto"),
            ("1", "opt-threads-1"),
            ("2", "opt-threads-2"),
            ("4", "opt-threads-4"),
            ("8", "opt-threads-8"),
            ("16", "opt-threads-16"),
        ]),
        [0, 0, 0],
    ),
    local("debug_view", C::Advanced, ALL, Kind::Switch, [0, 0, 0]),
    local("no_world", C::Advanced, ALL, Kind::Switch, [0, 0, 0]),
    rule("debug_build_key", C::Advanced, &[S4], Kind::Switch, [0, 0, 0]),
];

/// A group of the settings, which has a tab there: what all games share, one for each game, and what
/// new matches begin with.
pub struct Group {
    /// [`GENERAL`], [`MATCH`], or the name of a game ([`Game::name`]).
    pub name: &'static str,
    /// What it shows at first, under its headings: what a new player looks for in the first ten minutes.
    /// Whatever is new has to be worth the place of another. The names of the headings belong to texts,
    /// `page-options-<heading>`; an empty one has none. A key may be one of [`TOGETHER`].
    pub first: &'static [(&'static str, &'static [&'static str])],
    /// Of [`MATCH`]: what else is a rule people agree on, for whoever wants to see everything.
    pub more: &'static [&'static str],
}

impl Group {
    /// The keys it shows at first, those of [`TOGETHER`] one by one.
    pub fn keys(&self) -> impl Iterator<Item = &'static str> {
        let several = |key: &'static str| TOGETHER.iter().find(|t| t.0 == key).map_or(vec![key], |t| t.1.to_vec());
        self.first.iter().flat_map(|part| part.1).flat_map(move |key| several(key))
    }
}

pub const GENERAL: &str = "general";
pub const MATCH: &str = "match";

const fn of(name: &'static str, first: &'static [(&'static str, &'static [&'static str])]) -> Group {
    Group { name, first, more: &[] }
}

/// The settings, one group after the other. What a group does not show at first is behind one line at
/// its end, and the search finds it: options of all games in the general group, those of one or some
/// games in the group of each of them.
pub const GROUPS: &[Group] = &[
    of(
        GENERAL,
        &[
            ("", &["language"]),
            ("picture", &["fullscreen", "menu_size", "panel_size", "menu"]),
            ("sound", &["music_volume", "fx_volume"]),
            ("controls", &["keys", "pointer_size", "wasd_scroll"]),
            ("program", &["auto_updates", "debug_view"]),
        ],
    ),
    of(
        "s1",
        &[
            ("picture", &["look", "smooth_pixels"]),
            ("handling", &["building_places", "quick_orders", "road_preview", "window_comfort"]),
            ("play", &["first_pace", "first_fog", "settler_limit"]),
        ],
    ),
    of(
        "s2",
        &[
            ("picture", &["look", "graphics_packs", "soft_fog"]),
            ("handling", &["building_places", "road_preview", "building_ranges", "soldier_health"]),
            ("play", &["pace", "tool_ordering", "build_order"]),
        ],
    ),
    of(
        "s3",
        &[
            ("picture", &["look", "graphics_packs"]),
            ("handling", &["large_map", "house_signs", "placement_preview", "army_ranks"]),
            ("play", &["transport_order", "mono", "quick_steps", "fast_trails"]),
        ],
    ),
    of(
        "s4",
        &[
            ("picture", &["hd_graphics", "hd_ground"]),
            ("handling", &["side_columns", "large_map", "house_signs", "work_area", "ask_crush"]),
            ("play", &["settler_limit", "transport_order"]),
        ],
    ),
    of("widelands", &[("picture", &["look", "smooth_pixels"]), ("handling", &["building_places"]), ("play", &["mountain_stone"])]),
    Group {
        name: MATCH,
        first: &[
            ("start", &["start_kind", "start_choose", "usual_goods"]),
            ("goal", &["goal", "goal_time"]),
            ("peace", &["peace_time", "match_speed"]),
            ("players", &["guests", "experimental", "dark_tribe", "more_tribes", "same_tribes", "cheats"]),
            ("computers", &["computer_towers", "computer_pioneers"]),
        ],
        more: &[
            "random_peace",
            "computer_provoked",
            "peace_axis",
            "peaceful",
            "treaties",
            "no_defeat",
            "open_map",
            "economy_match",
            "start_time",
            "start_apart",
            "start_secret",
            "repeat_map",
            "host_speed",
            "net_delay",
            "shared_tribes",
            "handicap",
            "allied_ferries",
            "giving_up",
            "coop_campaign",
            "split_screen",
            "statistics_of_others",
            "cheats_ask",
            "more_harbors",
        ],
    },
];

/// Options that most people want alike: one line sets all of them, `opt-<name>` and `opt-<name>-desc`.
/// One by one they are among all the others of their group.
pub const TOGETHER: &[(&str, &[&str])] = &[
    ("look", &["look_buildings", "look_settlers", "look_goods", "look_nature", "look_ground"]),
    ("mono", &["mono_economy", "mono_military"]),
];

/// Options that belong together and have a page of their own behind one button, called
/// `page-topic-<name>`. `steering` is beside the keys.
pub const TOPICS: &[(&str, &[&str])] = &[(
    "steering",
    &[
        "wasd_scroll",
        "edge_scroll",
        "drag_land",
        "free_zoom",
        "zoom_to_pointer",
        "keys",
        "more_keys",
        "held_help",
        "quick_orders",
        "own_pointer",
        "pointer_size",
        "touch_buttons",
        "controller",
        "pad_strategy",
        "button_hints",
        "rumble",
    ],
)];

/// Choices that people see in another order than that of their values, which have to stay: each value
/// with the games that have it, or none for all games of the option.
pub(crate) const ROWS: &[(&str, &[(i32, &[Game])])] = &[("transport_order", &[(0, &[]), (2, &[S4]), (1, &[])])];

/// Switches that have become a value of a choice: the key of the switch, the choice, and its value for
/// a match where the switch was on and the choice as in the original. (With anything else chosen, the
/// switch did nothing.)
pub const BECAME: &[(&str, &str, i32)] = &[("transport_plus", "transport_order", 2)];

/// Words of choices that had to change: key of the option, former word, word
/// now.
pub(crate) const OLD_WORDS: &[(&str, &str, &str)] = &[];
