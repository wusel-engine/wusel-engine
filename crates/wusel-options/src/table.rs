// SPDX-License-Identifier: GPL-3.0-or-later

//! The table of all options.
//!
//! Every option is made with [`local`], [`personal`] or [`rule`]: a new one has to be put in
//! one of them. When in doubt, `rule`. The three numbers at the end are its
//! values in Vanilla (always 0, the original), Original and Wusel; what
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
/// offered them, and a new match does not have them. (Not all of them are rules.)
pub const EXPERIMENTAL: [&str; 3] = ["more_tribes", "view_3d", "test_versions"];

/// What this program adds to the interface of Settlers IV and nobody has approved yet: a match of that game looks and
/// works as in the original there until somebody asks for experimental things (option `experimental`), whatever their
/// preset says. The other games have it as the preset says. Whatever is approved leaves this list, and nothing else has
/// to be changed.
pub const WAITING: [&str; 1] = ["map_drawing"];

/// What simply belongs to a match, on in Wusel and off in Original: nobody is asked for it, and among the settings it is only
/// found by whoever searches for it.
pub const QUIET: [&str; 9] = [
    // the "?" at the panel, the chains of goods, the page with the savegames, the players and how strong they are
    "help_button",
    "chains_button",
    "save_page",
    "players_page",
    "house_damage",
    "placement_preview",
    "destination_list",
    "strongest_in",
    "signals",
];

/// Settled for everybody. Presets, files and codes still carry a value, but nobody asks for it, and nobody is offered it.
pub const SETTLED: [&str; 4] = ["river_mouths", "priests_apart", "replays", "unit_pictures"];

/// Agreed for a match like its other rules, but chosen for each of them anew and seen on their own: a match
/// with an hour of peace still has the rules of its preset.
pub const BESIDE: [&str; 12] = [
    "start_kind",
    "start_choose",
    "start_time",
    "start_apart",
    "start_secret",
    "repeat_map",
    "peace_time",
    "peace_wall",
    "peace_machines",
    "same_tribes",
    "more_tribes",
    "tribes",
];

/// As in the original in every new match, whatever a preset says: the host chooses it for that one match.
pub const ANEW: [&str; 1] = ["tribes"];

/// What is decided for every new match of a game, in "Original" as in "Wusel": nobody is asked for it and nobody finds it
/// there. Presets, files and codes still carry a value, other games have the option as before, and a match that has begun
/// keeps what it began with. Only whoever plays exactly as the original has none of it. See [`crate::decided`].
pub const DECIDED: &[(Game, &[(&str, i32)])] = &[(
    S4,
    &[
        ("make_way", 1),
        ("small_repairs", 1),
        ("blow_counts", 1),
        ("leader_for_all", 1),
        ("archers_retreat", 1),
        ("big_selection", 1),
        ("sturdy_computers", 1),
        ("computer_towers", 1),
        ("computer_pioneers", 1),
        ("computer_provoked", 1),
        ("settler_limit", 3),
        ("sites_first", 1),
        ("trade_both_ways", 1),
        ("signs_stay", 1),
        ("site_settings", 1),
        ("trades_at_once", 1),
        ("pioneer_ways", 1),
        ("priests_place", 1),
        ("healed_leave", 1),
        ("host_speed", 1),
        ("shared_tribes", 1),
        ("coop_campaign", 1),
        ("beaten_rest", 1),
        ("united_scripts", 1),
        ("archers_alike", 1),
        ("quarter_strength", 1),
        ("converted_beside", 1),
        ("lasting_ground", 1),
        ("level_first", 1),
        ("seats_count", 1),
        ("unload_there", 1),
        // (from here on the Dark Tribe has the rules of a tribe of its own)
        ("dark_full", 1),
        ("paths_planted", 0),
        ("same_tribes", 0),
        // (the wall, `peace_wall`, is the same rule, and people see it)
        ("peace_axis", 0),
        // (whoever plays alone sees all of them, whatever is agreed)
        ("statistics_of_others", 1),
        // (nobody chooses a place on the land any more: those of the map count, or what the host sets on its picture)
        ("start_choose", 0),
        ("start_time", 0),
        ("start_apart", 0),
        ("start_secret", 0),
    ],
)];

/// What the presets of the releases before [`DECIDED`] said where it was something else: Vanilla, Original, Wusel. Their
/// matches are compared with it, and what none of them had tells which ones these are.
pub(crate) const WAS: &[(Game, &[(&str, [i32; 3])])] = &[(
    S4,
    &[
        ("archers_alike", [0; 3]),
        ("quarter_strength", [0; 3]),
        ("converted_beside", [0; 3]),
        ("lasting_ground", [0; 3]),
        ("level_first", [0; 3]),
        ("seats_count", [0; 3]),
        ("unload_there", [0; 3]),
        ("dark_full", [0; 3]),
        ("stone_mine", [0, 0, 1]),
        ("transport_order", [0, 2, 1]),
        ("transport_limit_grows", [0; 3]),
    ],
)];

/// An option that goes with a value of another one in every new match of a game: what is carried for trade comes before the
/// workshops where transport is balanced.
pub(crate) const WITH: &[(Game, &str, (&str, i32))] = &[(S4, "trade_first", ("transport_order", 1))];

/// Rules that hardly anybody wants, off in every preset: in a match of this game only whoever searches for them finds them.
pub const SOUGHT: &[(Game, &[&str])] = &[(
    S4,
    &[
        "goods_early",
        "stock_targets",
        "tool_line",
        "tools_left",
        "endless_fish",
        "all_mines",
        "ground_stays",
        "houses_heal",
        "sign_room",
        "pioneers_allies",
        "allied_ferries",
        "peaceful",
        "handicap",
        "giving_up",
    ],
)];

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
    ("minimal", "opt-usual-goods-minimal"),
    ("minimal-plus", "opt-usual-goods-minimal-plus"),
]);

/// Name and explanation of a button in one box. The first: as the original shows them.
const EXPLAIN: Kind = Kind::Choice(&[ORIGINAL, ("pointer", "opt-explain-beside-pointer")]);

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
    global("language", Kind::Listed),
    global("fullscreen", Kind::Switch),
    // (from left to right; only those that are there are offered)
    global(
        "screen",
        Kind::Choice(&[
            ("system", "opt-screen-system"),
            ("1", "opt-screen-1"),
            ("2", "opt-screen-2"),
            ("3", "opt-screen-3"),
            ("4", "opt-screen-4"),
        ]),
    ),
    // (free while the match is paused, and in the menus)
    global("keep_pointer", Kind::Switch),
    // how large everything on the pages is: a matter of this screen and of somebody's eyes
    global("menu_size", Kind::Choice(&[("small", "opt-size-small"), ("normal", "opt-size-normal"), ("large", "opt-size-large"), ("largest", "opt-size-largest")])),
    // … and the whole picture for those who mix up some colours
    global("colour_filter", Kind::Choice(&[("off", "sp-off"), ("red-green", "opt-colour-filter-red-green"), ("blue-yellow", "opt-colour-filter-blue-yellow")])),
    // what the system draws with (which there are: see the engine)
    global(
        "graphics",
        Kind::Choice(&[
            ("system", "opt-graphics-system"),
            ("vulkan", "opt-graphics-vulkan"),
            ("gl", "opt-graphics-gl"),
            ("dx12", "opt-graphics-dx12"),
        ]),
    ),
    // for computers without a graphics card
    global("drawing", Kind::Choice(&[("itself", "opt-drawing-itself"), ("best", "opt-drawing-best"), ("simple", "opt-drawing-simple")])),
    global("fx_volume", Kind::Volume),
    global("music_volume", Kind::Volume),
    global("work_volume", Kind::Volume),
    Opt { games: &[S4], ..global("own_music", Kind::Switch) },
    global("sound_output", Kind::Listed),
    global("controller", Kind::Switch),
    // (in the order of the numbers in the file of the settings, where the first two were a switch)
    global("auto_updates", Kind::Choice(&[("off", "opt-updates-off"), ("before", "opt-updates-before"), ("beside", "opt-updates-beside"), ("ask", "opt-updates-ask")])),
    // which of them: those for everybody, or also those that are made to be tried
    global("test_versions", Kind::Choice(&[("finished", "opt-test-versions-finished"), ("test", "opt-test-versions-test")])),
    global("desktop_entry", Kind::Switch),
    global("show_changelog", Kind::Switch),
    global("crash_reports", Kind::Switch),
    // how long matches stay, and how much room those of each game may take (the numbers: see the engine)
    global("match_days", Kind::Choice(&[("7", "opt-match-days-7"), ("30", "opt-match-days-30"), ("90", "opt-match-days-90"), ("never", "opt-match-days-never")])),
    global("match_room", Kind::Choice(&[("5", "opt-match-room-5"), ("10", "opt-match-room-10"), ("20", "opt-match-room-20"), ("50", "opt-match-room-50")])),
    // the platform's service for matches over the internet, where there is one: off means that nothing
    // is ever asked of it (the local network and addresses need none)
    global("online_service", Kind::Switch),
    global("offer_warpzone", Kind::Switch),
    global("join_copies", Kind::Switch),
    // the menu of one original game also has what the others have (of this machine, so that nobody
    // needs a preset of their own to have friends over)
    global("guests", Kind::Switch),
    // what is still being tried out is offered nowhere until somebody asks for it, whatever their
    // preset, see `EXPERIMENTAL`
    global("experimental", Kind::Switch),
    // the free game, an add-on: without this no list of games has it, whatever is here
    global("widelands", Kind::Switch),
    // (it was a switch: "on" is the first of them)
    personal(
        "menu_match",
        C::Interface,
        ALL,
        Kind::Choice(&[("off", "opt-menu-match-off"), ("still", "opt-menu-match-still"), ("moving", "opt-menu-match-moving")]),
        [0, 1, 1],
    ),
    personal("resizable_window", C::Display, ALL, Kind::Switch, [0, 1, 1]),
    personal("fullscreen_key", C::Display, ALL, Kind::Switch, [1, 1, 1]),
    // (never a match with others)
    personal("pause_away", C::Interface, ALL, Kind::Switch, [0, 0, 0]),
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
    // (it had kinds of its own once: they are those of the next one, see `text::one_ground`)
    personal("hd_ground", C::Display, &[S4], Kind::Switch, [0, 1, 1]),
    // only seen: the installation's own two sets, and both together. Asked once, see the page `landscape`
    personal(
        "ground_set",
        C::Display,
        &[S4],
        Kind::Choice(&[
            ("map", "opt-ground-set-map"),
            ("first", "opt-ground-set-first"),
            ("new-world", "opt-ground-set-new-world"),
            ("snow", "opt-ground-set-snow"),
        ]),
        [0, 0, 0],
    ),
    // whether grounds end where the game's pictures do, or go over into each other
    personal("ground_edges", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("wusel", "opt-ground-edges-wusel")]), [0, 0, 1]),
    // what the player has handed over: other ground for II, winter for III
    local("graphics_packs", C::Display, &[S2, S3], Kind::Switch, [0, 1, 1]),
    // (each game has its own, see `APART`)
    local("look_buildings", C::Display, &[S2], LOOK, [0, 0, 0]),
    local("look_settlers", C::Display, &[S2], LOOK, [0, 0, 0]),
    local("look_goods", C::Display, &[S2], LOOK, [0, 0, 0]),
    local("look_nature", C::Display, &[S2], LOOK, [0, 0, 0]),
    local("look_ground", C::Display, &[S2], LOOK, [0, 0, 0]),
    local("look_buildings_s1", C::Display, &[S1], LOOK, [0, 0, 0]),
    local("look_settlers_s1", C::Display, &[S1], LOOK, [0, 0, 0]),
    local("look_goods_s1", C::Display, &[S1], LOOK, [0, 0, 0]),
    local("look_nature_s1", C::Display, &[S1], LOOK, [0, 0, 0]),
    local("look_ground_s1", C::Display, &[S1], LOOK, [0, 0, 0]),
    local("look_buildings_s3", C::Display, &[S3], LOOK, [0, 0, 0]),
    local("look_settlers_s3", C::Display, &[S3], LOOK, [0, 0, 0]),
    local("look_goods_s3", C::Display, &[S3], LOOK, [0, 0, 0]),
    local("look_nature_s3", C::Display, &[S3], LOOK, [0, 0, 0]),
    local("look_ground_s3", C::Display, &[S3], LOOK, [0, 0, 0]),
    local("look_buildings_widelands", C::Display, &[Widelands], LOOK, [0, 0, 0]),
    local("look_settlers_widelands", C::Display, &[Widelands], LOOK, [0, 0, 0]),
    local("look_goods_widelands", C::Display, &[Widelands], LOOK, [0, 0, 0]),
    local("look_nature_widelands", C::Display, &[Widelands], LOOK, [0, 0, 0]),
    local("look_ground_widelands", C::Display, &[Widelands], LOOK, [0, 0, 0]),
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
    local("look_romans_s4", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("vikings", "opt-look-s4-vikings"), ("mayans", "opt-look-s4-mayans"), ("trojans", "opt-look-s4-trojans")]), [0, 0, 0]),
    local("look_vikings_s4", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("romans", "opt-look-s4-romans"), ("mayans", "opt-look-s4-mayans"), ("trojans", "opt-look-s4-trojans")]), [0, 0, 0]),
    local("look_mayans_s4", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("romans", "opt-look-s4-romans"), ("vikings", "opt-look-s4-vikings"), ("trojans", "opt-look-s4-trojans")]), [0, 0, 0]),
    local("look_trojans_s4", C::Display, &[S4], Kind::Choice(&[ORIGINAL, ("romans", "opt-look-s4-romans"), ("vikings", "opt-look-s4-vikings"), ("mayans", "opt-look-s4-mayans")]), [0, 0, 0]),
    local("look_switch", C::Display, &[S1, S2, S3, S4, Widelands], Kind::Switch, [0, 1, 1]),
    // (what is chosen with that counts for so long)
    personal(
        "keep_look",
        C::Display,
        &[S1, S2, S3, S4, Widelands],
        Kind::Choice(&[("ask", "opt-keep-look-ask"), ("match", "opt-keep-look-match"), ("always", "opt-keep-look-always")]),
        [0, 0, 0],
    ),
    personal("view_3d", C::Display, &[S1, S2, S3, S4], Kind::Switch, [0, 0, 0]),
    personal(
        "view_3d_detail",
        C::Display,
        &[S1, S2, S3, S4],
        // (behind the first: the levels of `wusel_gpu3d::Care`)
        Kind::Choice(&[
            ("auto", "opt-view-3d-detail-auto"),
            ("full", "opt-view-3d-detail-full"),
            ("high", "opt-view-3d-detail-high"),
            ("low", "opt-view-3d-detail-low"),
            ("lowest", "opt-view-3d-detail-lowest"),
            ("plain", "opt-view-3d-detail-plain"),
        ]),
        [0, 0, 0],
    ),
    local("view_3d_days", C::Display, &[S1, S2, S3, S4], Kind::Switch, [0, 0, 1]),
    local("national_catapults", C::Display, &[S2], Kind::Switch, [0, 1, 1]),
    local("smooth_pixels", C::Display, &[S1, S2, S3, Widelands], Kind::Switch, [0, 0, 0]),
    local("soft_pictures", C::Display, &[S4], Kind::Switch, [0, 1, 1]),
    local(
        // (of IV alone: the pictures of the others are never sharpened, whatever somebody has chosen before)
        "sharpen",
        C::Display,
        &[S4],
        Kind::Choice(&[
            ("off", "opt-sharpen-off"),
            ("light", "opt-sharpen-light"),
            ("strong", "opt-sharpen-strong"),
            // as much as they get in the original
            ("hd", "opt-sharpen-hd"),
            ("hd-strong", "opt-sharpen-hd-strong"),
        ]),
        [0, 4, 4],
    ),
    local("soft_fog", C::Display, &[S2], Kind::Switch, [0, 1, 1]),
    local("stones_in_fog", C::Display, &[S4], Kind::Switch, [0, 0, 0]),
    local("free_zoom", C::Display, ALL, Kind::Switch, [0, 1, 1]),
    // (from the middle of the picture, unless somebody wants it otherwise)
    local("zoom_to_pointer", C::Display, ALL, Kind::Switch, [0, 0, 0]),
    local("match_settings", C::Interface, &[S1, S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("chains_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("match_statistics", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("help_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("map_words", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    // (before there was a third way, 0 and 1 were off and on)
    local("explain_beside", C::Interface, &[S4], EXPLAIN, [0, 1, 1]),
    // Settlers IV has it in `explain_beside`; the original of the others shows the name at once
    local("tips_rest", C::Interface, &[S1, S2, S3, Widelands], Kind::Switch, [0, 1, 1]),
    local("report_button", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    personal("touch_buttons", C::Interface, &[S1, S2, S4, Widelands], Kind::Switch, [0, 1, 1]),
    local("replays", C::Interface, ALL, Kind::Switch, [0, 0, 1]),
    // (a button that needs a program of somebody else)
    personal("replay_film", C::Interface, ALL, Kind::Switch, [0, 0, 0]),
    local(
        "repeat_build",
        C::Interface,
        &[S4],
        Kind::Choice(&[("off", "sp-off"), ("shift", "opt-repeat-build-shift"), ("always", "opt-repeat-build-always")]),
        [0, 1, 1],
    ),
    local("map_search", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("destination_list", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("save_name", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("save_page", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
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
    // (a key goes through the choices)
    personal(
        "relation_colours",
        C::Interface,
        ALL,
        Kind::Choice(&[
            ("off", "sp-off"),
            ("relation", "opt-relation-colours-relation"),
            ("sides", "opt-relation-colours-sides"),
        ]),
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
        // (also beside the look of the original)
        [2, 2, 2],
    ),
    local("counters", C::Interface, &[S3], Kind::Switch, [0, 0, 0]),
    // (two options in older files, see `stock_view` in text.rs)
    local(
        "stock_view",
        C::Interface,
        &[S4],
        Kind::Choice(&[
            ("panel", "opt-stock-view-panel"),
            ("corner", "opt-stock-view-corner"),
            ("both", "opt-stock-view-both"),
            ("nothing", "opt-stock-view-nothing"),
            ("numbers", "opt-stock-view-numbers"),
        ]),
        // (what the original shows is there in every preset)
        [0, 0, 0],
    ),
    // all three boxes below the panel; the gem of the overview folds it
    local("overview", C::Interface, &[S4], Kind::Choice(&[("classic", "opt-overview-classic"), ("modern", "opt-overview-modern"), ("folded", "opt-overview-folded")]), [0, 1, 1]),
    local("second_view", C::Interface, &[S4], Kind::Choice(&[ORIGINAL, ("off", "sp-off"), ("folded", "opt-second-view-folded")]), [0, 0, 0]),
    // everybody and the ten control groups, between the overview and the second view
    local("soldiers_box", C::Interface, &[S4], Kind::Choice(&[("off", "sp-off"), ("open", "opt-soldiers-box-open"), ("folded", "opt-second-view-folded")]), [0, 0, 1]),
    // the original's three steps are 10, 24 and 48 pixels for a step of the map, and it begins with the second
    local("view_farther", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("to_the_edges", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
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
        Kind::Choice(&[
            ("choosing", "opt-work-area-choosing"),
            ("off", "sp-off"),
            ("chosen", "opt-work-area-chosen"),
            ("placing", "opt-work-area-placing"),
        ]),
        [0, 0, 0],
    ),
    local("clear_letters", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    // (the original forgot the button: what is set at the building site counts for good)
    local("healer_area", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("many_houses", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("take_back", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    // (ordinary orders, which anybody could give by hand)
    local("strongest_in", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    // (Original keeps the right button that leads to them)
    local("unit_pictures", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    // (a box takes soldiers without their priests, and a spell is chosen for one time only)
    local("priests_apart", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
    local("goal_marks", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("attack_marks", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("signals", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("map_drawing", C::Interface, ALL, Kind::Switch, [0, 0, 1]),
    // (Wusel: our own everywhere, the same in every game and in the menus, whether the HD graphics are there or not. Without
    // those `best` is as `ours` and `hd` as `original`)
    local(
        "pointer",
        C::Interface,
        ALL,
        Kind::Choice(&[ORIGINAL, ("ours", "opt-pointer-ours"), ("best", "opt-pointer-best"), ("hd", "opt-pointer-hd")]),
        [0, 3, 1],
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
        [0, 0, 0],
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
    local("near_work", C::Interface, &[S4], Kind::Switch, [0, 0, 0]),
    local("farm_areas", C::Interface, &[S4], Kind::Switch, [0, 0, 1]),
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
    local("lesson_window", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("large_map", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("live_map", C::Interface, &[S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("menu_names", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    // one wrong click would be enough otherwise
    local("ask_crush", C::Interface, &[S4], ASK_CRUSH, [0, 0, 0]),
    local("more_keys", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("order_ring", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    local("order_routes", C::Interface, &[S3, S4], Kind::Switch, [0, 0, 0]),
    local("workshop_reasons", C::Interface, &[S3, S4], Kind::Switch, [0, 1, 1]),
    // (on a building site the original has them red, too)
    local("missing_goods", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("army_ranks", C::Interface, &[S3], Kind::Switch, [0, 1, 1]),
    local("explain_refusals", C::Interface, &[S1, S2, S3, S4], Kind::Switch, [0, 1, 1]),
    local("edge_scroll", C::Interface, &[S1, S2], Kind::Switch, [0, 0, 1]),
    local("drag_land", C::Interface, ALL, Kind::Switch, [0, 0, 0]),
    // (before there was a third way, 0 and 1 were off and on)
    local("drag_hides_pointer", C::Interface, ALL, DRAG_POINTER, [0, 1, 1]),
    local("editor_mouse", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local(
        "side_columns",
        C::Interface,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("click", "opt-side-columns-click"), ("open", "opt-side-columns-open")]),
        [0, 2, 2],
    ),
    // (the arrangement of the original stays in both presets that look like it)
    local("modern_panel", C::Interface, &[S4], Kind::Switch, [0, 0, 0]),
    local("message_kinds", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // how strong each computer player is, and nothing to write with where nobody reads
    local("players_page", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    // the panel's bars glide and show parts of a pixel; the strength says what it is made of
    local("fine_bars", C::Interface, &[S4], Kind::Switch, [0, 1, 1]),
    local("pad_strategy", C::Interface, ALL, Kind::Switch, [0, 1, 1]),
    local("button_hints", C::Interface, &[S1, S2, S3], Kind::Switch, [0, 1, 1]),
    local("rumble", C::Interface, &[S1, S2, S3], Kind::Switch, [0, 1, 1]),
    local("stereo_effects", C::Interface, &[S1, S2], Kind::Switch, [0, 0, 1]),
    local(
        "cd_music",
        C::Interface,
        &[S2],
        Kind::Choice(&[("recorded", "opt-cd-music-recorded"), ("instruments", "opt-cd-music-instruments"), ("card", "opt-cd-music-card")]),
        [0, 0, 0],
    ),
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
        [0, 0, 1],
    ),
    // (only the original's order of transports has a limit that could grow, and Wusel has another one)
    rule("transport_limit_grows", C::Gameplay, &[S4], Kind::Switch, [0, 1, 0]),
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
    rule(
        "paths_planted",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("computers", "opt-paths-planted-computers"), ("all", "opt-paths-planted-all")]),
        [0, 1, 1],
    ),
    // (whom people may play, a bit for each tribe: see [`crate::tribes`]. The host chooses it for each match, see [`ANEW`])
    rule("tribes", C::Gameplay, &[S4], amount(Unit::Pieces, crate::tribes::OWN, (1, crate::tribes::ALL), 1), [0; 3]),
    rule("archers_retreat", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    // (before there was a third way, 0 and 1 were off and on)
    rule(
        "leader_for_all",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("group", "opt-leader-for-all-group"), ("around", "opt-leader-for-all-around")]),
        [0, 1, 1],
    ),
    rule("signs_stay", C::Gameplay, &[S3, S4], Kind::Switch, [0, 0, 1]),
    rule(
        "sign_room",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[ORIGINAL, ("close", "opt-sign-room-close"), ("far", "opt-sign-room-far")]),
        // (as in the original: a mountain full of them is hard to read)
        [0, 0, 0],
    ),
    // (network games: whoever plays alone can always use them, as in the originals)
    rule("cheats", C::Gameplay, ALL, Kind::Switch, [0, 0, 0]),
    rule("blow_counts", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("trade_both_ways", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("trade_first", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
    // (whoever arranges the match sends its map)
    local("river_mouths", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("small_repairs", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("sites_first", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("site_settings", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    rule("tool_line", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
    rule("trades_at_once", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
    // (off everywhere: as in the original somebody has to work there, or its player starts it by hand)
    rule("goods_early", C::Gameplay, &[S4], Kind::Switch, [0, 0, 0]),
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
    // (nobody is asked: `DECIDED`)
    rule("archers_alike", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("quarter_strength", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("converted_beside", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("lasting_ground", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("level_first", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("seats_count", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("unload_there", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    rule("dark_full", C::Gameplay, &[S4], Kind::Switch, [0, 1, 1]),
    local("game_speed", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("turn_back", C::Gameplay, ALL, Kind::Switch, [0, 0, 1]),
    local("after_match", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("leave_asks", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    local("cheats_ask", C::Gameplay, ALL, Kind::Switch, [0, 1, 1]),
    rule("first_fog", C::Gameplay, &[S1], Kind::Switch, [0, 0, 0]),
    rule("first_pace", C::Gameplay, &[S1], Kind::Choice(&[ORIGINAL, ("quick", "opt-first-pace-quick")]), [0, 0, 0]),
    rule("pace", C::Gameplay, &[S2], Kind::Choice(&[ORIGINAL, ("roots", "opt-pace-roots")]), [0, 0, 0]),
    // (tribes to choose besides the game's own: nothing changes for whoever does not. Settlers IV has "tribes")
    rule("more_tribes", C::Gameplay, &[S3], Kind::Switch, [0, 0, 1]),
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
    // (both only count where there is a peace)
    rule(
        "peace_wall",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[("off", "sp-off"), ("teams", "opt-peace-wall-teams"), ("own", "opt-peace-wall-own")]),
        [0, 0, 1],
    ),
    rule(
        "peace_machines",
        C::Gameplay,
        &[S4],
        Kind::Choice(&[("at-once", "opt-peace-machines-at-once"), ("15", "opt-peace-machines-15"), ("30", "opt-peace-machines-30")]),
        [0, 0, 1],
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
        [0, 0, 1],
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
    rule("stone_mine", C::Economy, &[S4], Kind::Switch, [0, 1, 1]),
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
    rule("beaten_rest", C::Gameplay, &[S4], Kind::Switch, [0, 0, 1]),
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
    local("no_world", C::Advanced, ALL, Kind::Switch, [0, 0, 0]),
    rule("debug_build_key", C::Advanced, &[S4], Kind::Switch, [0, 0, 0]),
];

/// A group of the settings, which has a place of its own there: what is about the player in all games, one for each game, and
/// what is agreed for a match, which the settings only name.
pub struct Group {
    /// [`GENERAL`], [`SCREEN`], [`STEERING`], [`MATCH`], or the name of a game ([`Game::name`]).
    pub name: &'static str,
    /// What it shows, under its headings: what a new player looks for in the first ten minutes. Whatever is new has to be
    /// worth the place of another, for the search finds everything else. The names of the headings belong to texts,
    /// `page-options-<heading>`; an empty one has none. A key may be one of [`TOGETHER`].
    pub first: &'static [(&'static str, &'static [&'static str])],
    /// Of [`MATCH`]: what else is a rule people agree on.
    pub more: &'static [&'static str],
}

impl Group {
    /// The keys it shows, those of [`TOGETHER`] one by one.
    pub fn keys(&self) -> impl Iterator<Item = &'static str> {
        let several = |key: &'static str| TOGETHER.iter().find(|t| t.0 == key).map_or(vec![key], |t| t.1.to_vec());
        self.first.iter().flat_map(|part| part.1).flat_map(move |key| several(key))
    }
}

pub const GENERAL: &str = "general";
pub const SCREEN: &str = "screen";
pub const SOUND: &str = "sound";
pub const STEERING: &str = "steering";
pub const MATCH: &str = "match";

const fn of(name: &'static str, first: &'static [(&'static str, &'static [&'static str])]) -> Group {
    Group { name, first, more: &[] }
}

/// The settings, one group after the other. What none of them names has no place there, and the search finds it. An option of
/// all games may stand in the first groups and in those of games: in the menu of one game it is with that game, else with
/// what is about all of them.
pub const GROUPS: &[Group] = &[
    of(GENERAL, &[("", &["language", "auto_updates", "test_versions", "match_days", "match_room", "widelands"])]),
    of(SCREEN, &[("", &["fullscreen", "menu_size", "panel_size", "keep_look", "relation_colours"])]),
    of(SOUND, &[("", &["music_volume", "fx_volume"])]),
    of(STEERING, &[("", &["keys", "zoom_to_pointer", "wasd_scroll", "pointer_size"])]),
    of("s1", &[("", &["panel_size", "relation_colours", "view_3d", "view_3d_detail", "view_3d_days"])]),
    of("s2", &[("", &["panel_size", "graphics_packs", "relation_colours", "cd_music", "view_3d", "view_3d_detail", "view_3d_days"])]),
    of("s3", &[("", &["panel_size", "graphics_packs", "relation_colours", "view_3d", "view_3d_detail", "view_3d_days"])]),
    of("s4", &[("", &["overview", "panel_size", "ask_crush", "ground_set", "hd_graphics", "relation_colours", "view_3d", "view_3d_detail", "view_3d_days"])]),
    of("widelands", &[("", &["panel_size", "smooth_pixels", "relation_colours"])]),
    Group {
        name: MATCH,
        first: &[
            ("start", &["start_kind", "start_choose", "usual_goods"]),
            ("goal", &["goal", "goal_time"]),
            ("peace", &["peace_time", "peace_wall", "peace_machines", "match_speed"]),
            ("players", &["guests", "more_tribes", "same_tribes", "cheats"]),
        ],
        more: &[
            "random_peace",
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
            "net_delay",
            "shared_tribes",
            "handicap",
            "allied_ferries",
            "giving_up",
            "split_screen",
            "statistics_of_others",
            "cheats_ask",
            "more_harbors",
        ],
    },
];

/// Options that most people want alike: one line sets all of them, `opt-<name>` and `opt-<name>-desc`
/// ([`shared`] names).
/// One by one they are among all the others of their group.
pub const TOGETHER: &[(&str, &[&str])] = &[
    ("look", &["look_buildings", "look_settlers", "look_goods", "look_nature", "look_ground"]),
    ("look_s1", &["look_buildings_s1", "look_settlers_s1", "look_goods_s1", "look_nature_s1", "look_ground_s1"]),
    ("look_s3", &["look_buildings_s3", "look_settlers_s3", "look_goods_s3", "look_nature_s3", "look_ground_s3"]),
    (
        "look_widelands",
        &["look_buildings_widelands", "look_settlers_widelands", "look_goods_widelands", "look_nature_widelands", "look_ground_widelands"],
    ),
    ("mono", &["mono_economy", "mono_military"]),
];

/// What is chosen for each game by itself, though it is the same question everywhere: the option of
/// Settlers II, whose key once was that of all games, and those of the others. Texts and names of lines
/// ([`TOGETHER`]) are those of the first. A preset that has only the first means it for all of them.
pub const APART: &[(&str, &[(Game, &str)])] = &[
    ("look", &[(S1, "look_s1"), (S3, "look_s3"), (Widelands, "look_widelands")]),
    ("look_buildings", &[(S1, "look_buildings_s1"), (S3, "look_buildings_s3"), (Widelands, "look_buildings_widelands")]),
    ("look_settlers", &[(S1, "look_settlers_s1"), (S3, "look_settlers_s3"), (Widelands, "look_settlers_widelands")]),
    ("look_goods", &[(S1, "look_goods_s1"), (S3, "look_goods_s3"), (Widelands, "look_goods_widelands")]),
    ("look_nature", &[(S1, "look_nature_s1"), (S3, "look_nature_s3"), (Widelands, "look_nature_widelands")]),
    ("look_ground", &[(S1, "look_ground_s1"), (S3, "look_ground_s3"), (Widelands, "look_ground_widelands")]),
];

/// The name that this option or line shares with those of other games ([`APART`]): mostly its own.
pub fn shared(name: &str) -> &str {
    APART.iter().find(|a| a.1.iter().any(|x| x.1 == name)).map_or(name, |a| a.0)
}

/// What an option or line is called for this game ([`APART`]): mostly the same for all.
pub fn of_game(name: &'static str, game: Game) -> &'static str {
    let own = APART.iter().find(|a| a.0 == name).and_then(|a| a.1.iter().find(|x| x.0 == game));
    own.map_or(name, |x| x.1)
}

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
pub(crate) const OLD_WORDS: &[(&str, &str, &str)] = &[("explain_beside", "frame", "pointer"), ("explain_beside", "line", "pointer")];
