//! The table: complete, and what it promises holds for every option.

use std::collections::BTreeSet;
use wusel_options::{BECAME, BUILTIN, CATEGORIES, Category, GENERAL, GROUPS, Game, Kind, MATCH, OPTIONS, Preset, Scope, TOGETHER, TOPICS, VANILLA, find, list, renew_rules, search, value_in};

#[test]
fn keys_and_values() {
    let mut keys = BTreeSet::new();
    for o in OPTIONS {
        for key in [o.key].iter().chain(o.old) {
            assert!(keys.insert(*key), "{key} twice");
            assert!(key.chars().all(|c| c.is_ascii_lowercase() || c == '_'), "{key}");
        }
        assert_eq!(o.scope == Scope::Global, o.cat == Category::General, "{}", o.key);
        assert!(!o.games.is_empty(), "{}: for which games?", o.key);
        if o.in_presets() {
            // (what the original shows as well and can be switched off here, and the key for
            // the full screen, which is the same everywhere)
            let original = i32::from(matches!(o.key, "site_houses" | "fullscreen_key"));
            assert_eq!(o.presets[VANILLA], original, "{} in Vanilla", o.key);
            for v in o.presets {
                assert_eq!(o.clean(v), v, "{}", o.key);
            }
            assert!(!matches!(o.kind, Kind::Volume | Kind::Language), "{}: only for the machine", o.key);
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
    for o in OPTIONS.iter().filter(|o| o.kind != Kind::Language) {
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
        "settler_limit",
        "big_selection",
        "make_way",
        "sturdy_computers",
        "computer_towers",
        "computer_pioneers",
        "computer_provoked",
        "dark_tribe",
        "archers_retreat",
        "leader_for_all",
        "signs_stay",
        "sign_room",
        "cheats",
        "blow_counts",
        "trade_both_ways",
        "market_room",
        "trade_call_back",
        "trade_first",
        "small_repairs",
        "sites_first",
        "site_settings",
        "tool_line",
        "pioneer_ways",
        "pioneers_allies",
        "tools_left",
        "priests_place",
        "healed_leave",
        "houses_heal",
        "united_scripts",
        "first_fog",
        "more_tribes",
        "handicap",
        "open_map",
        "peaceful",
        // what people agree on before a match
        "peace_time",
        "peace_axis",
        "same_tribes",
        "allied_ferries",
        "giving_up",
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
        "menu",
        "menus_tidy",
        "menus_drawn",
        // only what is proposed to the host: the match has "peace_time"
        "random_peace",
        // the same with the goods at the start
        "usual_goods",
        "menu_match",
        "menu_hour",
        "resizable_window",
        "fullscreen_key",
        "frame_limit",
        "net_delay",
        "hd_graphics",
        "hd_ground",
        "ground_set",
        "hd_memory",
        "graphics_packs",
        "soft_fog",
        "stones_in_fog",
        "match_settings",
        "chains_button",
        "match_statistics",
        "help_button",
        "explain_beside",
        "report_button",
        "touch_buttons",
        "replays",
        "repeat_build",
        "map_search",
        "community_maps",
        "destination_list",
        "save_name",
        "save_page",
        "autosave_copies",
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
        "debug_view",
        "no_world",
        "look_buildings",
        "look_settlers",
        "look_goods",
        "look_nature",
        "look_ground",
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
        "look_switch",
        "national_catapults",
        "smooth_pixels",
        "sharpen",
        "free_zoom",
        "zoom_to_pointer",
        "window_comfort",
        "quick_orders",
        "road_preview",
        "building_places",
        "place_colours",
        // the colours say the same
        "player_numbers",
        // F7 shows it to anybody
        "clock",
        "counters",
        "side_block",
        "to_the_edges",
        "message_list",
        "chat_see_through",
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
        "copy_orders",
        "unit_finder",
        "wounded_share",
        "box_first",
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
        "map_marks",
        "panel_map",
        "panel_size",
        "large_map",
        // (who is in the fog stays there)
        "live_map",
        "menu_names",
        "fifty_at_once",
        "ask_crush",
        "more_keys",
        "held_help",
        "order_ring",
        "order_routes",
        "workshop_reasons",
        // everybody could count and multiply
        "army_ranks",
        "explain_refusals",
        "edge_scroll",
        "drag_land",
        "editor_mouse",
        "drag_hides_pointer",
        "map_middle",
        "side_columns",
        "message_kinds",
        // (the levels were chosen before the match for everybody to see)
        "players_page",
        "second_view",
        "fine_bars",
        "pad_strategy",
        "button_hints",
        "rumble",
        "stereo_effects",
        "few_equal_sounds",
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
/// and its own key never comes back. (What a built-in preset holds may change on purpose: files and
/// codes of presets carry all their values.)
#[test]
fn nothing_released_changes() {
    let released = "resizable_window 0 1 1|fullscreen_key 1 1 1|hd_graphics 0 2 2 off small full|hd_ground 0 0 1 off map lava snow\
        |touch_buttons 0 1 1|replays 0 0 1|repeat_build 0 1 1 off shift always|map_search 0 1 1|transport_order 0 2 1 original balanced plus\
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

const LANGUAGES: [&str; 6] = ["en", "de", "fr", "es", "zh-Hans", "ru"];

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
            has(&format!("opt-{name}"));
            has(&format!("opt-{name}-desc"));
        }
        for b in BUILTIN {
            has(&format!("preset-{b}"));
            has(&format!("preset-{b}-desc"));
        }
        // two options with one name could not be told apart
        let names: BTreeSet<_> = OPTIONS.iter().map(|o| &texts[&o.name_key()]).collect();
        assert_eq!(names.len(), OPTIONS.len(), "{lang}");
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
        assert!(keys(search("debug", &[], |k| text(&texts, k))).contains(&"debug_view"), "{lang}");
    }
    assert!(keys(search("diagnose", &[], |k| text(&de, k))).contains(&"debug_view"));
    assert!(keys(search("mogeln", &[], |k| text(&de, k))).contains(&"cheats"));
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
    assert_eq!([Game::S3, Game::S4].map(|g| value_in(&plus.rules(&[g]), o.key)), [0, 2]);
    // as Classic in III, which knows no difference there
    let mut p = Preset::own("Mine", 1);
    p.set(o, 0);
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

/// What the settings show at first is short, there is such an option, and it does something in the game
/// under whose name it stands.
#[test]
fn groups_of_the_settings() {
    for g in GROUPS {
        // (what is still being tried out is only seen by those who ask for it)
        let lines: Vec<&str> = g.first.iter().flat_map(|part| part.1).copied().filter(|key| !wusel_options::EXPERIMENTAL.contains(key)).collect();
        assert!((1..=14).contains(&lines.len()), "{}: {lines:?}", g.name);
        let keys: Vec<&str> = g.keys().chain(g.more.iter().copied()).collect();
        for (n, key) in keys.iter().enumerate() {
            let o = find(key).unwrap_or_else(|| panic!("{}: no option {key}", g.name));
            assert!(!keys[..n].contains(key), "{}: {key} twice", g.name);
            match g.name {
                GENERAL => assert_eq!(o.games.len(), Game::ALL.len(), "{key} is not for all games"),
                MATCH => {}
                game => assert!(o.games.contains(&Game::from_name(game).unwrap()), "{key} does nothing in {game}"),
            }
            let of_match = GROUPS.iter().any(|m| m.name == MATCH && m.name != g.name && (m.more.contains(key) || m.keys().any(|k| k == *key)));
            assert!(!of_match, "{key} is a rule of a match");
        }
    }
    let names: Vec<&str> = GROUPS.iter().map(|g| g.name).collect();
    let games = Game::ALL.iter().map(|g| g.name());
    assert_eq!(names, std::iter::once(GENERAL).chain(games).chain([MATCH]).collect::<Vec<_>>());
    // one line can only set what has the same values in the same games
    for (name, all) in TOGETHER {
        let all: Vec<_> = all.iter().map(|key| find(key).unwrap()).collect();
        assert!(find(name).is_none() && all.windows(2).all(|w| w[0].kind == w[1].kind && w[0].games == w[1].games), "{name}");
    }
    for (name, of) in TOPICS {
        assert!(of.iter().enumerate().all(|(n, key)| find(key).is_some() && !of[..n].contains(key)), "{name}: {of:?}");
    }
}
