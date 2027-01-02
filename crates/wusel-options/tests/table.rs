//! The table: complete, and what it promises holds for every option.

use std::collections::BTreeSet;
use wusel_options::{APART, BECAME, BUILTIN, CATEGORIES, Category, DECIDED, GENERAL, GROUPS, Game, Kind, MATCH, OPTIONS, Preset, RECOMMENDED, SCREEN, SOUGHT, SOUND, STEERING, Scope, TOGETHER, TOPICS, VANILLA, VANILLA_PLUS, find, is_decided, is_sought, list, of_game, renew_rules, search, shared, value_in};

#[test]
fn keys_and_values() {
    let mut keys = BTreeSet::new();
    for o in OPTIONS {
        for key in [o.key].iter().chain(o.old) {
            assert!(keys.insert(*key), "{key} twice");
            assert!(key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'), "{key}");
        }
        assert_eq!(o.scope == Scope::Global, o.cat == Category::General, "{}", o.key);
        assert!(!o.games.is_empty(), "{}: for which games?", o.key);
        if o.in_presets() {
            // (what the original shows as well and can be switched off here, and the key for
            // the full screen, which is the same everywhere)
            let original = match o.key {
                "site_houses" | "fullscreen_key" => 1,
                // (the time and the frame rate stand there in every look)
                "clock" => 2,
                _ => 0,
            };
            assert_eq!(o.presets[VANILLA], original, "{} in Vanilla", o.key);
            for v in o.presets {
                assert_eq!(o.clean(v), v, "{}", o.key);
            }
            assert!(!matches!(o.kind, Kind::Volume | Kind::Listed), "{}: only for the machine", o.key);
        }
        match o.kind {
            Kind::Choice(words) => {
                assert!(words.len() > 1 && words.iter().map(|w| w.0).collect::<BTreeSet<_>>().len() == words.len(), "{}", o.key);
                let good = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
                assert!(words.iter().all(|w| w.0.chars().all(good)), "{}", o.key);
                assert!(words[1..].iter().all(|w| w.0 != "original"), "{}: that word is the value 0", o.key);
            }
            Kind::Amount(a) => assert!(a.min <= a.original && a.original <= a.max && a.step > 0 && a.min >= 0, "{}", o.key),
            _ => {}
        }
    }
    for c in CATEGORIES {
        assert!(list(&[], Some(c)).next().is_some(), "{c:?} is empty");
    }
}

/// Pressing a button long enough leads through all values and back, both ways.
#[test]
fn round_and_round() {
    for o in OPTIONS.iter().filter(|o| o.kind != Kind::Listed) {
        for dir in [1, -1] {
            let mut seen = BTreeSet::from([0]);
            let mut v = o.step(0, dir);
            while v != 0 {
                assert_eq!(o.clean(v), v, "{}", o.key);
                assert!(seen.insert(v), "{}: {v} again, but not the original", o.key);
                v = o.step(v, dir);
            }
            let all = match o.kind {
                Kind::Switch => 2,
                Kind::Volume => 11,
                Kind::Choice(words) => words.len(),
                _ => 2,
            };
            assert!(seen.len() >= all, "{}: {seen:?}", o.key);
            if let Kind::Amount(a) = o.kind {
                let ends = [a.min, a.max].map(|v| o.clean(v));
                assert!(ends.iter().all(|v| seen.contains(v)), "{}: {seen:?}", o.key);
            }
        }
    }
    let radius = find("stonemason_range").unwrap();
    assert_eq!([radius.step(0, 1), radius.step(6, 1), radius.step(24, 1), radius.step(0, -1)], [10, 0, 1, 6]);
    assert_eq!([radius.clean(8), radius.clean(-5), radius.clean(99), radius.clean(0)], [0, 1, 24, 0]);
}

/// Which options every player of a network game shares. A new option goes into
/// one of the lists: think about whether a player could change the game for the
/// others, or gain an edge, with it. All options that change the rules of a game
/// only (the categories Economy and Military) are shared.
#[test]
fn shared_or_personal() {
    let rule = [
        "transport_order",
        "transport_limit_grows",
        "settler_limit",
        "big_selection",
        "make_way",
        "sturdy_computers",
        "computer_towers",
        "computer_pioneers",
        "computer_provoked",
        "paths_planted",
        "tribes",
        "archers_retreat",
        "leader_for_all",
        "signs_stay",
        "sign_room",
        "cheats",
        "blow_counts",
        "trade_both_ways",
        "trade_first",
        "small_repairs",
        "sites_first",
        "site_settings",
        "tool_line",
        "trades_at_once",
        "goods_early",
        "pioneer_ways",
        "pioneers_allies",
        "tools_left",
        "priests_place",
        "healed_leave",
        "houses_heal",
        "united_scripts",
        "archers_alike",
        "quarter_strength",
        "converted_beside",
        "lasting_ground",
        "level_first",
        "seats_count",
        "unload_there",
        "dark_full",
        "first_fog",
        "more_tribes",
        "handicap",
        "open_map",
        "peaceful",
        // what people agree on before a match
        "peace_time",
        "peace_wall",
        "peace_machines",
        "peace_axis",
        "same_tribes",
        "allied_ferries",
        "giving_up",
        "beaten_rest",
        "economy_match",
        "goal",
        "goal_time",
        // hides what the others could see
        "statistics_of_others",
        "no_defeat",
        "quick_steps",
        "fire_duration",
        "shared_tribes",
        // time passes as fast for everybody
        "match_speed",
        "host_speed",
        "coop_campaign",
        "debug_build_key",
        "treaties",
        "mono_economy",
        "mono_military",
        "fast_trails",
        // where people begin is the same for all of them
        "start_kind",
        "start_choose",
        "start_time",
        "start_apart",
        "start_secret",
        "pace",
        "first_pace",
        // the same land for all
        "repeat_map",
    ];
    // looks and handling of Settlers II: only what one player sees and how they give
    // orders the original allows as well; game speed: single player only
    let local = [
        // only what is proposed to the host: the match has "peace_time"
        "random_peace",
        // the same with the goods at the start
        "usual_goods",
        "menu_match",
        "resizable_window",
        "pause_away",
        "fullscreen_key",
        "frame_limit",
        "net_delay",
        "hd_graphics",
        "hd_ground",
        "ground_set",
        "ground_edges",
        "hd_memory",
        "graphics_packs",
        "soft_fog",
        "stones_in_fog",
        "match_settings",
        "chains_button",
        "match_statistics",
        "help_button",
        "map_words",
        "explain_beside",
        "tips_rest",
        "report_button",
        "touch_buttons",
        "replays",
        "replay_film",
        "repeat_build",
        "map_search",
        "destination_list",
        "save_name",
        "save_page",
        "save_folders",
        "save_builds",
        "vehicle_details",
        "keys",
        "wasd_scroll",
        "game_speed",
        // only for whoever plays alone; it is told to nobody as a match won
        "turn_back",
        "after_match",
        "leave_asks",
        "cheats_ask",
        "split_screen",
        "frame_log",
        // how a machine computes the match, never what comes out
        "threads",
        "no_world",
        "look_buildings",
        "look_settlers",
        "look_goods",
        "look_nature",
        "look_ground",
        "look_buildings_s1",
        "look_settlers_s1",
        "look_goods_s1",
        "look_nature_s1",
        "look_ground_s1",
        "look_buildings_s3",
        "look_settlers_s3",
        "look_goods_s3",
        "look_nature_s3",
        "look_ground_s3",
        "look_buildings_widelands",
        "look_settlers_widelands",
        "look_goods_widelands",
        "look_nature_widelands",
        "look_ground_widelands",
        "look_first",
        "look_romans",
        "look_vikings",
        "look_japanese",
        "look_nubians",
        "look_barbarians",
        "look_empire",
        "look_atlanteans",
        "look_frisians",
        "look_amazons",
        "look_tribes",
        "look_romans_s4",
        "look_vikings_s4",
        "look_mayans_s4",
        "look_trojans_s4",
        "look_switch",
        "keep_look",
        "view_3d",
        "view_3d_detail",
        "view_3d_days",
        "national_catapults",
        "smooth_pixels",
        "soft_pictures",
        "sharpen",
        "free_zoom",
        "zoom_to_pointer",
        "window_comfort",
        "quick_orders",
        "road_preview",
        "building_places",
        "place_colours",
        // who is whose friend, everybody can look up
        "relation_colours",
        // the colours say the same
        "player_numbers",
        // everybody has it, in every look
        "clock",
        "counters",
        "stock_view",
        // (every number of it is on one of the pages)
        "overview",
        // the main view shows as much
        "view_farther",
        // (the groups are on the page of the soldiers)
        "soldiers_box",
        "to_the_edges",
        "ware_pages",
        // one could look into every house
        "house_signs",
        "house_damage",
        // the circles are in the lists of numbers
        "ranges",
        // the original shows it to anybody who sets it
        "work_area",
        "healer_area",
        "many_houses",
        "take_back",
        // anybody could choose and send them by hand
        "strongest_in",
        // one could choose them on the land one by one
        "unit_pictures",
        "priests_apart",
        "goal_marks",
        // the message about it leads there
        "attack_marks",
        // allies could tell each other in the chat
        "signals",
        "map_drawing",
        "pointer",
        "own_pointer",
        "pointer_size",
        // everybody could count this out, or ask for the place without a mark
        "building_ranges",
        "military_aid",
        "soldier_health",
        // not in network games
        "computer_thoughts",
        "site_houses",
        "placement_preview",
        "near_work",
        // anybody can move the area there by hand
        "farm_areas",
        "map_marks",
        "panel_map",
        "panel_size",
        "lesson_window",
        "large_map",
        // (who is in the fog stays there)
        "live_map",
        "menu_names",
        "ask_crush",
        "more_keys",
        "order_ring",
        "order_routes",
        "workshop_reasons",
        // (every number is there without it)
        "missing_goods",
        // everybody could count and multiply
        "army_ranks",
        "explain_refusals",
        "edge_scroll",
        "drag_land",
        "editor_mouse",
        "drag_hides_pointer",
        "map_middle",
        "side_columns",
        "modern_panel",
        "message_kinds",
        // (the levels were chosen before the match for everybody to see)
        "players_page",
        "second_view",
        "fine_bars",
        "clear_letters",
        "pad_strategy",
        "button_hints",
        "rumble",
        "stereo_effects",
        "cd_music",
        "few_equal_sounds",
        "river_mouths",
    ];
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        let want = if matches!(o.cat, Category::Economy | Category::Military) || rule.contains(&o.key) {
            Scope::Rule
        } else {
            assert!(local.contains(&o.key), "{}: shared by every player or only for one? (rule or local)", o.key);
            Scope::Local
        };
        assert_eq!(o.scope, want, "{}", o.key);
    }
}

/// Keys, words and values of the released versions. Never change or remove a key or a word here;
/// what is new comes at the end. A switch that is a value of a choice now is named with that value,
/// and its own key never comes back. (`hd_ground` was a choice, too: `grounds_of_older_presets`. What a built-in preset holds may change on purpose: files and
/// codes of presets carry all their values.)
#[test]
fn nothing_released_changes() {
    let released = "resizable_window 0 1 1|fullscreen_key 1 1 1|hd_graphics 0 2 2 off small full|hd_ground 0 1 1\
        |ground_set 0 0 0 map first new-world snow|touch_buttons 0 1 1|replays 0 0 1|repeat_build 0 1 1 off shift always|map_search 0 1 1|transport_order 0 0 1 original balanced plus\
        |settler_limit 0 3 3 original double quadruple none|big_selection 0 1 1|game_speed 0 1 1|split_screen 0 0 0|shared_tribes 0 0 1\
        |coop_campaign 0 0 1|frame_log 0 1 1 off auto on|hd_memory 0 0 0 auto 128 256 512 1024|debug_build_key 0 0 0";
    for line in released.split('|') {
        let mut words = line.split_whitespace();
        let o = find(words.next().unwrap()).unwrap();
        let presets: Vec<i32> = words.by_ref().take(3).map(|v| v.parse().unwrap()).collect();
        assert_eq!(o.presets[..], presets, "{line}");
        match o.kind {
            Kind::Choice(own) => assert!(words.eq(own.iter().map(|w| w.0)), "{line}"),
            kind => assert_eq!((kind, words.next()), (Kind::Switch, None), "{line}"),
        }
    }
    assert!(BECAME.contains(&("transport_plus", "transport_order", 2)));
    for (switch, choice, v) in BECAME {
        let o = find(choice).unwrap();
        assert!(find(switch).is_none() && matches!(o.kind, Kind::Choice(words) if words.get(*v as usize).is_some()), "{switch}");
    }
}

/// The wheel of the mouse zooms from the middle of the picture in every game, until somebody chooses the pointer.
#[test]
fn the_wheel_zooms_from_the_middle() {
    let o = find("zoom_to_pointer").unwrap();
    assert_eq!((o.presets, o.games), ([0, 0, 0], find("free_zoom").unwrap().games));
}

/// Original and the preset beside it differ in how a game plays, never in its graphics: those are the best there are in
/// both, and IV's in HD and sharp: whoever chooses Original would else have a game that looks worse than the same one beside
/// it. Only the strict preset has them as they were.
/// (And night never falls in an original.)
#[test]
fn graphics_are_the_same_in_every_preset() {
    assert_eq!(find("view_3d_days").unwrap().presets, [0, 0, 1]);
    for o in OPTIONS.iter().filter(|o| o.key != "view_3d_days" && o.in_presets() && o.cat == Category::Display && o.games.iter().any(|g| *g != Game::S4)) {
        assert_eq!(o.presets[VANILLA_PLUS], o.presets[RECOMMENDED], "{}", o.key);
    }
    let sharp = ["hd_graphics", "hd_ground", "sharpen", "soft_pictures"].map(|key| find(key).unwrap().presets);
    assert_eq!(sharp, [[0, 2, 2], [0, 1, 1], [0, 4, 4], [0, 1, 1]]);
    assert_eq!(find("sharpen").unwrap().games, [Game::S4], "no other game is ever sharpened");
}

#[test]
fn built_in_presets() {
    let [vanilla, plus, recommended] = [0, 1, 2].map(Preset::builtin);
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        assert_eq!([&vanilla, &plus, &recommended].map(|p| p.value(o)), o.presets, "{}", o.key);
    }
    // each adds something, for the games that have rules of their own too
    for game in [Game::S2, Game::S4] {
        let more = |a: usize, b: usize| list(&[game], None).any(|o| o.scope == Scope::Rule && o.presets[a] != o.presets[b]);
        assert!(more(0, 1) && more(1, 2), "{game:?}");
    }
    assert_eq!(Preset::by_id(BUILTIN[1]).unwrap().base, 1);
    assert!(Preset::by_id("mine").is_none());
}

/// The catalogues of the client hold the texts.
fn catalog(lang: &str) -> std::collections::BTreeMap<String, String> {
    let path = format!("{}/../wusel-engine/i18n/{lang}.ftl", env!("CARGO_MANIFEST_DIR"));
    let ftl = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let line = |l: &str| l.split_once(" = ").map(|(k, v)| (k.to_owned(), v.trim().to_owned()));
    ftl.lines().filter(|l| l.starts_with(|c: char| c.is_ascii_alphabetic())).filter_map(line).collect()
}

const LANGUAGES: [&str; 7] = ["en", "de", "fr", "es", "zh-Hans", "ru", "pl"];

#[test]
fn texts_in_every_language() {
    let english = catalog("en");
    for lang in LANGUAGES {
        let texts = catalog(lang);
        let has = |key: &str| assert!(texts.get(key).is_some_and(|t| !t.is_empty()), "{lang}: {key}");
        for o in OPTIONS {
            has(&o.name_key());
            has(&o.desc_key());
            if let Kind::Choice(words) = o.kind {
                words.iter().for_each(|w| has(w.1));
                let names: BTreeSet<_> = words.iter().map(|w| &texts[w.1]).collect();
                assert_eq!(names.len(), words.len(), "{lang}: {}: two choices with one name", o.key);
            }
            if lang != "en" {
                assert_ne!(texts[&o.desc_key()], english[&o.desc_key()], "{lang}: {} is not translated", o.key);
            }
        }
        for c in CATEGORIES {
            has(c.key());
            has(&format!("{}-desc", c.key()));
        }
        for (name, _) in TOGETHER {
            let name = shared(name);
            has(&format!("opt-{name}"));
            has(&format!("opt-{name}-desc"));
        }
        for b in BUILTIN {
            has(&format!("preset-{b}"));
            has(&format!("preset-{b}-desc"));
        }
        // two options with one name could not be told apart
        // (the same one of several games stands under the name of its game)
        let all = || OPTIONS.iter().filter(|o| shared(o.key) == o.key);
        let names: BTreeSet<_> = all().map(|o| &texts[&o.name_key()]).collect();
        assert_eq!(names.len(), all().count(), "{lang}");
    }
}

/// The help of an option is read in passing: one or two sentences. The rest stands behind "Details".
#[test]
fn help_is_short() {
    let english = catalog("en");
    for lang in LANGUAGES {
        let texts = catalog(lang);
        for o in OPTIONS {
            let (help, more) = (&texts[&o.desc_key()], o.desc_key().replace("-desc", "-more"));
            let long = help.chars().count();
            assert!(long <= 220, "{lang}: the help of {} has {long} letters; what goes beyond two short sentences is for {more}", o.key);
            assert_eq!(texts.contains_key(&more), english.contains_key(&more), "{lang}: {more}");
        }
    }
}

#[test]
fn search_and_filter() {
    let (en, de) = (catalog("en"), catalog("de"));
    let keys = |found: Vec<&wusel_options::Opt>| found.iter().map(|o| o.key).collect::<Vec<_>>();
    let text = |texts: &std::collections::BTreeMap<String, String>, k: &str| texts.get(k).cloned().unwrap_or_default();
    assert!(keys(search("replay", &[], |k| text(&en, k))).contains(&"replays"));
    assert!(search("  ", &[], |k| text(&en, k)).is_empty());
    assert!(search("zzzz-nothing", &[], |k| text(&en, k)).is_empty());
    let word = de["opt-split-screen"].split_whitespace().next().unwrap().to_uppercase();
    assert!(keys(search(&word, &[], |k| text(&de, k))).contains(&"split_screen"));
    // also by a word that stands in no name: what people call it, in every language
    for lang in LANGUAGES {
        let texts = catalog(lang);
        let word = texts["opt-cheats-words"].split_whitespace().next().unwrap().to_owned();
        assert!(keys(search(&word, &[], |k| text(&texts, k))).contains(&"cheats"), "{lang}");
    }
    assert!(keys(search("mogeln", &[], |k| text(&de, k))).contains(&"cheats"));
    // (whoever wants to be asked before a building goes)
    for (lang, words) in [
        ("en", &["destroy", "demolish", "confirm", "confirmation", "delete"][..]),
        ("de", &["zerstör", "Zerstören", "Bestätigung", "bestätigen", "abreißen", "Abriss", "löschen"]),
        ("fr", &["détruire", "démolir", "confirmer", "confirmation"]),
        ("es", &["destruir", "derribar", "demoler", "confirmar"]),
        ("pl", &["zniszczyć", "zburzyć", "rozbiórka", "potwierdzenie"]),
        ("ru", &["уничтожить", "снести", "снос", "подтверждение"]),
        ("zh-Hans", &["摧毁", "拆除", "确认"]),
    ] {
        let texts = catalog(lang);
        for word in words {
            assert!(keys(search(word, &[Game::S4], |k| text(&texts, k))).contains(&"ask_crush"), "{lang}: {word}");
        }
    }
    // (the interface "Classic" was called "Original" before, and the option "Wusel interface")
    for (lang, words) in [
        ("en", ["Original", "Classic", "Wusel interface"]),
        ("de", ["Original", "Klassisch", "Wusel-Oberfläche"]),
        ("fr", ["Original", "Classique", "Interface Wusel"]),
        ("es", ["Original", "Clásica", "Interfaz Wusel"]),
        ("pl", ["Oryginał", "Klasyczny", "Interfejs Wusel"]),
        ("ru", ["Оригинал", "Классический", "Интерфейс Wusel"]),
        ("zh-Hans", ["原版", "经典", "Wusel 界面"]),
    ] {
        let texts = catalog(lang);
        for word in words {
            assert!(keys(search(word, &[Game::S4], |k| text(&texts, k))).contains(&"overview"), "{lang}: {word}");
        }
        assert_eq!(texts["opt-overview-classic"], words[1], "{lang}");
    }
    // by game
    assert!(keys(search("woodcutter", &[Game::S2], |k| text(&en, k))).contains(&"woodcutter_range"));
    assert!(!keys(search("woodcutter", &[Game::S4], |k| text(&en, k))).contains(&"woodcutter_range"));
    let of = |games: &[Game], cat| list(games, cat).map(|o| o.key).collect::<Vec<_>>();
    assert_eq!(of(&[Game::S4], Some(Category::Economy)), ["stock_targets", "stone_mine", "endless_fish", "all_mines", "ground_stays"]);
    assert!(of(&[Game::S3], None).contains(&"replays") && !of(&[Game::S3], None).contains(&"hd_ground"));
    // (the pictures of Settlers IV can be seen in every game)
    assert!(Game::ALL.iter().all(|g| of(&[*g], None).contains(&"hd_graphics")));
    assert_eq!(of(&[], None).len(), OPTIONS.len());
}

#[test]
fn rules_of_a_match() {
    let mine = Preset::builtin(2);
    let s4 = mine.rules(&[Game::S4]);
    assert_eq!((value_in(&s4, "transport_order"), value_in(&s4, "settler_limit")), (1, 3));
    assert!(s4.iter().all(|(k, _)| find(k).is_some_and(|o| o.scope == Scope::Rule && o.games.contains(&Game::S4))));
    let odd = [("settler_limit".to_owned(), 99), ("from_the_future".to_owned(), 3)];
    assert_eq!((value_in(&odd, "settler_limit"), value_in(&odd, "peaceful")), (3, 0));
}

/// Three choices for the transports of IV, two for III, in an order of their own; what III does not have
/// is as in the original there.
#[test]
fn choices_of_one_game() {
    let o = find("transport_order").unwrap();
    assert_eq!([&[][..], &[Game::S4], &[Game::S3], &[Game::S3, Game::S4]].map(|g| o.row(g)), [vec![0, 2, 1], vec![0, 2, 1], vec![0, 1], vec![0, 2, 1]]);
    assert_eq!([o.step(0, 1), o.step(2, 1), o.step(1, 1), o.step(0, -1)], [2, 1, 0, 1]);
    assert_eq!([Game::S3, Game::S4].map(|g| o.in_games(2, &[g])), [0, 2]);
    let plus = Preset::builtin(1);
    assert_eq!([Game::S3, Game::S4].map(|g| value_in(&plus.rules(&[g]), o.key)), [0, 0]);
    // as Original in III, which knows no difference there
    let mut p = Preset::own("Mine", 1);
    p.set(o, 2);
    assert_eq!([Game::S3, Game::S4].map(|g| value_in(&p.rules(&[g]), o.key)), [0, 2]);
    assert_eq!([Game::S3, Game::S4].map(|g| p.has_rules_of(&plus, &[g])), [true, false]);
    // every other choice: its values as they are
    let other = find("settler_limit").unwrap();
    assert_eq!((other.row(&[Game::S4]), other.only(2).len()), (vec![0, 1, 2, 3], 0));
}

/// The rules of a match that another release wrote: a switch and a choice beside it.
#[test]
fn rules_of_other_releases() {
    // (order, plus) and what they were together
    for (order, plus, now) in [(0, 0, 0), (0, 1, 2), (1, 0, 1), (1, 1, 1)] {
        for turn in [false, true] {
            let mut rules = vec![("transport_plus".to_owned(), plus), ("peaceful".to_owned(), 1), ("transport_order".to_owned(), order)];
            if turn {
                rules.reverse();
            }
            assert_eq!(value_in(&rules, "transport_order"), now, "{order} {plus}");
            renew_rules(&mut rules);
            assert_eq!((value_in(&rules, "transport_order"), value_in(&rules, "peaceful"), rules.len()), (now, 1, 2), "{order} {plus}");
        }
    }
    // from the time before the choice
    let mut old = vec![("transport_plus".to_owned(), 1)];
    renew_rules(&mut old);
    assert_eq!(old, [("transport_order".to_owned(), 2)]);
}

/// A choice of a people names it, and nothing else does.
#[test]
fn peoples() {
    let mut options = 0;
    for o in OPTIONS {
        let Kind::Choice(words) = o.kind else {
            assert!(o.people(1).is_none(), "{}", o.key);
            continue;
        };
        let named: Vec<_> = (0..words.len() as i32).filter_map(|v| o.people(v)).collect();
        if named.is_empty() {
            continue;
        }
        options += 1;
        assert!(o.people(0).is_none() && o.people(-1).is_none() && o.people(99).is_none());
        assert_eq!(named.len(), words.len() - 1, "{}", o.key);
        for ((game, _), word) in named.iter().zip(&words[1..]) {
            assert!(word.0.starts_with(game.name()), "{}", word.0);
        }
        assert_eq!(named.iter().collect::<BTreeSet<_>>().len(), named.len());
    }
    // (of I, four of II, five of Widelands)
    assert_eq!(options, 10);
}

/// What each game has for itself is one option for each of them, with the same choices, and one line.
#[test]
fn the_same_for_each_game() {
    let games = [Game::S1, Game::S2, Game::S3, Game::Widelands];
    for (first, own) in APART {
        let all = games.map(|g| of_game(first, g));
        assert!(all[1] == *first && own.len() == 3 && all.iter().collect::<BTreeSet<_>>().len() == 4, "{first}");
        assert!(all.iter().all(|name| shared(name) == *first), "{first}");
        for (name, game) in all.iter().zip(games) {
            let line = TOGETHER.iter().find(|t| t.0 == *name);
            let options = line.map_or_else(|| vec![*name], |t| t.1.to_vec()).into_iter().map(|key| find(key).unwrap());
            for o in options {
                let like = find(shared(o.key)).unwrap();
                assert!(o.games == [game] && o.kind == like.kind && o.presets == like.presets && o.name_key() == like.name_key(), "{}", o.key);
            }
            // (whose pictures: only the search finds them)
            assert!(!GROUPS.iter().any(|g| g.first.iter().any(|part| part.1.contains(name))), "{name}");
        }
    }
    assert_eq!([shared("replays"), of_game("replays", Game::S1), of_game("look_goods", Game::S4)], ["replays", "replays", "look_goods"]);
}

/// What the settings show at first is short, there is such an option, and it does something in the game
/// under whose name it stands.
#[test]
fn groups_of_the_settings() {
    for g in GROUPS {
        // (what is still being tried out is only seen by those who ask for it)
        let lines: Vec<&str> = g.first.iter().flat_map(|part| part.1).copied().filter(|key| !wusel_options::EXPERIMENTAL.contains(key)).collect();
        assert!((1..=if g.name == MATCH { 14 } else { 9 }).contains(&lines.len()), "{}: {lines:?}", g.name);
        let keys: Vec<&str> = g.keys().chain(g.more.iter().copied()).collect();
        for (n, key) in keys.iter().enumerate() {
            let o = find(key).unwrap_or_else(|| panic!("{}: no option {key}", g.name));
            assert!(!keys[..n].contains(key), "{}: {key} twice", g.name);
            match g.name {
                GENERAL | SCREEN | SOUND | STEERING => assert_eq!(o.games.len(), Game::ALL.len(), "{key} is not for all games"),
                MATCH => {}
                game => assert!(o.games.contains(&Game::from_name(game).unwrap()), "{key} does nothing in {game}"),
            }
            assert!(g.name == MATCH || o.scope != Scope::Rule, "{key} is a rule: it is chosen with the match");
            let of_match = GROUPS.iter().any(|m| m.name == MATCH && m.name != g.name && (m.more.contains(key) || m.keys().any(|k| k == *key)));
            assert!(!of_match, "{key} is a rule of a match");
        }
    }
    let names: Vec<&str> = GROUPS.iter().map(|g| g.name).collect();
    let games = Game::ALL.iter().map(|g| g.name());
    assert_eq!(names, [GENERAL, SCREEN, SOUND, STEERING].into_iter().chain(games).chain([MATCH]).collect::<Vec<_>>());
    // one line can only set what has the same values in the same games
    for (name, all) in TOGETHER {
        let all: Vec<_> = all.iter().map(|key| find(key).unwrap()).collect();
        assert!(find(name).is_none() && all.windows(2).all(|w| w[0].kind == w[1].kind && w[0].games == w[1].games), "{name}");
    }
    for (name, of) in TOPICS {
        assert!(of.iter().enumerate().all(|(n, key)| find(key).is_some() && !of[..n].contains(key)), "{name}: {of:?}");
    }
}

/// Nobody is asked for it, so it has to be right by itself: off in the original, on in Wusel, and only the player sees it.
#[test]
fn what_is_quiet_is_right_by_itself() {
    for key in wusel_options::QUIET {
        let o = wusel_options::find(key).unwrap_or_else(|| panic!("{key} is gone"));
        assert_eq!((o.scope, o.presets[0], o.presets[2]), (wusel_options::Scope::Local, 0, 1), "{key}");
        assert!(!wusel_options::WAITING.contains(&key), "{key}");
    }
}

/// What waits for a word in Settlers IV is there, belongs to the player alone, and has something of the original to fall back on.
#[test]
fn what_waits_is_of_the_interface() {
    for key in wusel_options::WAITING {
        let o = wusel_options::find(key).unwrap_or_else(|| panic!("{key} is gone"));
        assert!(o.scope == wusel_options::Scope::Local && o.fits(&[wusel_options::Game::S4]), "{key}");
    }
}

/// What is decided in a game and what only the search finds there are rules of that game, each in one list only, and what
/// hardly anybody wants is off in every preset.
#[test]
fn what_is_decided_in_a_game() {
    let fits = |key: &str, game: Game| find(key).unwrap_or_else(|| panic!("no option {key}")).fits(&[game]);
    for (game, all) in DECIDED {
        for (n, (key, v)) in all.iter().enumerate() {
            let o = find(key).unwrap_or_else(|| panic!("no option {key}"));
            assert!(fits(key, *game) && o.scope == Scope::Rule && o.clean(*v) == *v, "{key}");
            assert!(!all[..n].iter().any(|d| d.0 == *key), "{key} twice");
            assert!(is_decided(key, *game) && !is_sought(key, *game), "{key}");
        }
    }
    for (game, all) in SOUGHT {
        for (n, key) in all.iter().enumerate() {
            let o = find(key).unwrap_or_else(|| panic!("no option {key}"));
            assert!(fits(key, *game) && o.scope == Scope::Rule && !all[..n].contains(key), "{key}");
            assert_eq!(o.presets, [0; 3], "{key}");
        }
    }
    assert!(is_decided("trade_first", Game::S4) && !is_decided("transport_order", Game::S4) && !is_decided("tribes", Game::S4));
    // the other games have what they had
    assert!(OPTIONS.iter().all(|o| !is_decided(o.key, Game::S3) && !is_sought(o.key, Game::S3)));
}

/// Nobody is asked any more for what is decided wherever there is such a rule: no page names it.
#[test]
fn what_is_decided_is_on_no_page() {
    let gone = |key: &str| find(key).is_some_and(|o| o.games.iter().all(|g| is_decided(key, *g)));
    for g in GROUPS {
        let named: Vec<&str> = g.keys().filter(|key| gone(key)).collect();
        assert!(named.is_empty(), "{}: {named:?}", g.name);
    }
}
