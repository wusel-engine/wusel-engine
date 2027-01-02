//! Name tables that connect the GUI files' tooltip names (read from the
//! user's exe) to the game's symbolic names (`GOOD_*`, `SETTLER_*`,
//! `BUILDING_*`). The abbreviations are the ones the HE uses in its
//! tooltip names, e.g. `GUI_GOODS_PLANKS_TT`.

use std::collections::HashMap;

/// The page with houses to live in and what is beside them.
pub const TOWN: usize = 12;
/// The side bar with a tribe's twelve ornamental buildings.
pub const ORNAMENTS: usize = 52;

/// The overview below the side panel, and the second view of the map below that.
pub const OVERVIEW: usize = 1;
pub const WINDOW: usize = 2;
/// The picture in the panel [`WINDOW`]: x, y, width, height.
pub const WINDOW_RECT: [u32; 4] = [16, 50, 174, 190];
/// Buttons of that panel: choose what it shows; and how large.
pub const CROSSHAIR: u16 = 642;
pub const WINDOW_ZOOMS: [(u16, f32); 3] = [(643, 10.0 / 24.0), (644, 1.0), (645, 2.0)];

/// Whether a building type is one of these.
pub fn is_ornament(btype: u16) -> bool {
    (64..=75).contains(&btype)
}

/// Symbolic name of the ornamental building of a button (`EYECATCH_ROM02` → `EYECATCHER02`).
pub fn ornament(abbr: &str) -> Option<String> {
    let number = abbr.strip_prefix("EYECATCH_")?.trim_start_matches(|c: char| c.is_ascii_uppercase());
    (number.len() == 2).then(|| format!("EYECATCHER{number}"))
}

/// Prefixes of the build menu's tooltip names.
pub const BUILD_PREFIXES: &[&str] = &["GUI_BB_", "GUI_NEW_"];

/// Build-menu tooltip name (without prefix and _TT) → building type name.
pub const BUILD_BUTTONS: &[(&str, &[&str])] = &[
    ("WOOD", &["WOODCUTTERHUT"]),
    ("FORR", &["FORESTERHUT"]),
    ("SAWMI", &["SAWMILL"]),
    ("STONE", &["STONECUTTERHUT"]),
    ("STONM", &["STONEMINE"]),
    ("RESSM", &["RESIDENCESMALL"]),
    ("RESMI", &["RESIDENCEMEDIUM"]),
    ("RESBIG", &["RESIDENCEBIG"]),
    ("IRONM", &["IRONMINE"]),
    ("IRONSM", &["SMELTIRON"]),
    ("COALM", &["COALMINE"]),
    ("COALMH", &["CHARCOALMAKER"]),
    ("GOLDM", &["GOLDMINE"]),
    ("GOLDSM", &["SMELTGOLD"]),
    ("SULFM", &["SULFURMINE"]),
    // (the Trojans' button)
    ("SULM", &["SULFURMINE"]),
    ("TOOLSM", &["TOOLSMITH"]),
    ("WEAPSM", &["WEAPONSMITH"]),
    ("SHEEPF", &["ANIMALRANCH"]),
    ("PIGF", &["ANIMALRANCH"]),
    ("GOATF", &["ANIMALRANCH"]),
    ("GOOSE", &["ANIMALRANCH"]),
    ("BUTCH", &["SLAUGHTERHOUSE"]),
    ("GRAINF", &["GRAINFARM"]),
    ("WINDMI", &["MILL"]),
    ("FISHER", &["FISHERHUT"]),
    ("HUNTER", &["HUNTERHUT"]),
    ("WATER", &["WATERWORKHUT"]),
    ("BAKER", &["BAKERY"]),
    ("WINE", &["VINYARD"]),
    ("BEEKH", &["BEEKEEPERHUT"]),
    ("MEADMH", &["MEADMAKERHUT"]),
    ("AGAVF", &["AGAVEFARMERHUT"]),
    ("TEQMW", &["TEQUILAMAKERHUT"]),
    ("SUNF", &["SUNFLOWERFARMERHUT"]),
    ("OILP", &["SUNFLOWEROILMAKERHUT"]),
    ("MARKET", &["MARKETPLACE"]),
    ("SHIPY", &["SHIPYARDA", "SHIPYARD"]),
    ("HARB", &["PORTA", "PORT"]),
    ("STORAR", &["STORAGEAREA"]),
    ("DONFA", &["DONKEYRANCH"]),
    ("TEMPS", &["SMALLTEMPLE"]),
    ("TEMPB", &["BIGTEMPLE"]),
    ("TOWSM", &["GUARDTOWERSMALL"]),
    ("TOWBI", &["GUARDTOWERBIG"]),
    ("TOWLO", &["LOOKOUTTOWER"]),
    ("CASTLE", &["CASTLE"]),
    ("BARRA", &["BARRACKS"]),
    ("AMMO", &["AMMOMAKERHUT"]),
    ("ARRW", &["AMMOMAKERHUT"]),
    // (a name of its own is defined as well, but no tribe has that building)
    ("GUNPO", &["AMMOMAKERHUT"]),
    ("HOSPIT", &["HEALERHUT"]),
    ("VEHICL", &["VEHICLEHALL"]),
];

/// Good abbreviation in tooltip names (`GUI_GOODS_*`, `GUI_CTT_*`,
/// `GUI_CTW_*`, `GUI_DIST_*`, `GUI_NEW_*`) → good name (`GOOD_*`).
pub const GOOD_ABBR: &[(&str, &str)] = &[
    ("LOG", "LOG"),
    ("PLANKS", "BOARD"),
    ("STON", "STONE"),
    ("COAL", "COAL"),
    ("IRONO", "IRONORE"),
    ("IRON", "IRONBAR"),
    ("GOLDO", "GOLDORE"),
    ("GOLD", "GOLDBAR"),
    ("AXE", "AXE"),
    ("HAMR", "HAMMER"),
    ("HAMM", "HAMMER"),
    ("PICK", "PICKAXE"),
    ("FISHPL", "ROD"),
    ("FISHP", "ROD"),
    ("SCYTH", "SCYTHE"),
    ("SHOV", "SHOVEL"),
    ("SAW", "SAW"),
    ("AMMO", "AMMO"),
    ("ARMR", "ARMOR"),
    ("SWRD", "SWORD"),
    ("BOW", "BOW"),
    ("POWDR", "GUNPOWDER"),
    ("SULF", "SULFUR"),
    ("BREAD", "BREAD"),
    ("FISH", "FISH"),
    ("FLOUR", "FLOUR"),
    ("GRAIN", "GRAIN"),
    ("GRAI", "GRAIN"),
    ("MEAT", "MEAT"),
    ("WATR", "WATER"),
    ("WATER", "WATER"),
    ("WINE", "WINE"),
    ("MEAD", "MEAD"),
    ("HNEY", "HONEY"),
    ("HONEY", "HONEY"),
    ("TEQUIL", "TEQUILA"),
    ("TEQUILA", "TEQUILA"),
    ("AGAV", "AGAVE"),
    ("AGAVE", "AGAVE"),
    ("SHEEP", "SHEEP"),
    ("PIGS", "PIG"),
    ("PIG", "PIG"),
    ("GOATS", "GOAT"),
    ("GOAT", "GOAT"),
    ("GOOSE", "GOOSE"),
    ("BAXE", "BATTLEAXE"),
    ("BLOWG", "BLOWGUN"),
    ("SUNF", "SUNFLOWER"),
    ("SUNFL", "SUNFLOWER"),
    ("OIL", "SUNFLOWEROIL"),
    ("SUNOIL", "SUNFLOWEROIL"),
    ("CATA", "BACKPACKCATAPULT"),
    ("BPCATA", "BACKPACKCATAPULT"),
    ("ARRW", "EXPLOSIVEARROW"),
];

/// Tooltip prefixes whose remainder is a good abbreviation.
pub const GOOD_PREFIXES: &[&str] = &[
    "GUI_GOODS_",
    "GUI_CTT_",
    "GUI_CTW_",
    "GUI_DIST_",
    "GUI_NEW_",
];

/// Job abbreviation (`GUI_JOB_*`) → settler type names
/// (soldiers: all three levels).
pub const JOB_ABBR: &[(&str, &[&str])] = &[
    ("DIG", &["DIGGER"]),
    ("BUILD", &["BUILDER"]),
    ("BAKR", &["BAKER"]),
    ("FISH", &["FISHER"]),
    ("FOR", &["FORESTER"]),
    ("HEALR", &["HEALER"]),
    ("HUNT", &["HUNTER"]),
    ("MILLR", &["MILLER"]),
    ("MINER", &["MINEWORKER"]),
    ("SAW", &["SAWMILLWORKER"]),
    ("SHIPBUI", &["SHIPYARDWORKER"]),
    ("SMELT", &["SMELTER"]),
    ("SMITH", &["SMITH"]),
    ("STON", &["STONECUTTER"]),
    ("WATR", &["WATERWORKER"]),
    ("WOOD", &["WOODCUTTER"]),
    ("GEOL", &["GEOLOGIST"]),
    ("PION", &["PIONEER"]),
    ("SABO", &["SABOTEUR"]),
    ("GARD", &["GARDENER"]),
    ("PRIEST", &["PRIEST"]),
    ("THIEF", &["THIEF"]),
    ("BUTCH", &["BUTCHER"]),
    ("AMMOM", &["AMMOMAKER"]),
    ("POWDRM", &["AMMOMAKER"]),
    ("SHEEP", &["FARMERANIMALS"]),
    ("PIG", &["FARMERANIMALS"]),
    ("GOAT", &["FARMERANIMALS"]),
    ("GOOSE", &["FARMERANIMALS"]),
    ("GRAIN", &["FARMERGRAIN"]),
    ("TEMPLWO", &["TEMPLE_SERVANT"]),
    ("VEHICLM", &["VEHICLEMAKER"]),
    ("WINE", &["VINTNER"]),
    ("AGAV", &["AGAVEFARMER"]),
    ("TEQ", &["TEQUILAMAKER"]),
    ("BEEK", &["BEEKEEPER"]),
    ("MEADM", &["MEADMAKER"]),
    ("COALM", &["CHARCOALMAKER"]),
    ("SFARM", &["SUNFLOWERFARMER"]),
    ("SOILM", &["SUNFLOWEROILMAKER"]),
    ("SWORD", &["SWORDSMAN_01", "SWORDSMAN_02", "SWORDSMAN_03"]),
    ("BOW", &["BOWMAN_01", "BOWMAN_02", "BOWMAN_03"]),
    ("MEDIC", &["MEDIC_01", "MEDIC_02", "MEDIC_03"]),
    ("AXEW", &["AXEWARRIOR_01", "AXEWARRIOR_02", "AXEWARRIOR_03"]),
    (
        "BLOWG",
        &[
            "BLOWGUNWARRIOR_01",
            "BLOWGUNWARRIOR_02",
            "BLOWGUNWARRIOR_03",
        ],
    ),
    (
        "BPCATA",
        &[
            "BACKPACKCATAPULTIST_01",
            "BACKPACKCATAPULTIST_02",
            "BACKPACKCATAPULTIST_03",
        ],
    ),
    ("SQLEAD", &["SQUADLEADER"]),
];

/// Specialists in the settler-production page (`GUI_SPEC_*`) → settler type.
pub const SPEC_ABBR: &[(&str, &str)] = &[
    ("GARD", "GARDENER"),
    ("GEOL", "GEOLOGIST"),
    ("SABO", "SABOTEUR"),
    ("PION", "PIONEER"),
    ("THIEF", "THIEF"),
];

/// Soldier kinds for the warrior statistics: (job tooltip abbreviation,
/// settler type names by level).
#[allow(dead_code)]
pub const SOLDIERS: &[(&str, &[&str])] = &[
    ("SWORD", &["SWORDSMAN_01", "SWORDSMAN_02", "SWORDSMAN_03"]),
    ("BOW", &["BOWMAN_01", "BOWMAN_02", "BOWMAN_03"]),
    ("MEDIC", &["MEDIC_01", "MEDIC_02", "MEDIC_03"]),
    ("AXEW", &["AXEWARRIOR_01", "AXEWARRIOR_02", "AXEWARRIOR_03"]),
    (
        "BLOWG",
        &[
            "BLOWGUNWARRIOR_01",
            "BLOWGUNWARRIOR_02",
            "BLOWGUNWARRIOR_03",
        ],
    ),
    (
        "BPCATA",
        &[
            "BACKPACKCATAPULTIST_01",
            "BACKPACKCATAPULTIST_02",
            "BACKPACKCATAPULTIST_03",
        ],
    ),
    ("SQLEAD", &["SQUADLEADER"]),
];

/// Sub-tab tooltip name → page container.
pub const SUB_TABS: &[(&str, usize)] = &[
    ("GUI_SUB_BASIC_TT", 9),
    ("GUI_SUB_METAL_TT", 10),
    ("GUI_SUB_FOOD_TT", 11),
    ("GUI_SUB_TOWN_TT", 12),
    ("GUI_SUB_MILIT_TT", 13),
    ("GUI_SUB_JOBOVERVIEW_TT", 31),
    ("GUI_SUB_BASICOCCUPATIONS_TT", 32),
    ("GUI_SUB_SEPRO_TT", 30),
    ("GUI_SUB_FIND_TT", 29),
    ("GUI_SUB_AVGOODS_TT", 27),
    ("GUI_SUB_DIST_TT", 26),
    ("GUI_SUB_PRIO_TT", 25),
    ("GUI_SUB_STWA_TT", 28),
    ("GUI_SUB_STLAND_TT", 75),
    ("GUI_SUB_STGOOD_TT", 76),
    ("GUI_SUB_GRAPH_TT", 36),
    ("GUI_SUB_SND_TT", 37),
    ("GUI_SUB_EXTENDEDTIPS_TT", 38),
    ("GUI_SUB_MSG_TT", 39),
    ("GUI_SUB_SAVE_TT", 33),
    ("GUI_SUB_BRIEF_TT", 35),
    ("GUI_SUB_QUIT_TT", 34),
    ("GUI_SUB_CHAT_TT", 58),
];

/// The bar with the tabs of the statistics.
pub const STATISTICS: usize = 6;

/// Main tabs (container 0): tooltip name → (tab bar container, default page).
pub const MAIN_TABS: &[(&str, usize, usize)] = &[
    ("GUI_MAIN_BUILD_TT", 3, 9),
    ("GUI_MAIN_SETL_TT", 4, 31),
    ("GUI_MAIN_PROD_TT", 5, 27),
    ("GUI_MAIN_STAT_TT", 6, 28),
    ("GUI_MAIN_OPT_TT", 7, 36),
    ("GUI_MAIN_LOSA_TT", 8, 33),
];

/// Captions of option labels next to a toggle: toggle tooltip → text name.
pub const OPTION_CAPTIONS: &[(&str, &str)] = &[
    ("GUI_SND_SNDONF_TT", "GUI_ACP_SND_SOUNDFX"),
    ("GUI_SND_MUSONF_TT", "GUI_ACP_SND_MUSIC"),
    ("GUI_SND_VCHONF_TT", "GUI_ACP_SND_VOICE"),
    ("GUI_SND_USERSONGS_TT", "GUI_ACP_SND_USERSONGS"),
    ("GUI_ETT_TT", "GUI_ACP_ETOOL_EXTEND"),
    ("GUI_SCROLLING_TT", "GUI_ACP_ETOOL_SCROLLING"),
    ("GUI_SHOWMESSAGES_TT", "GUI_ACP_ETOOL_SHOWMESSAGES"),
    ("GUI_GRAPHICS_TEXQUALLOW_TT", "GUI_ACP_GR_LOW"),
    ("GUI_GRAPHICS_TEXQUALHIGH_TT", "GUI_ACP_GR_HIGH"),
    ("GUI_GRAPHICS_FILTERINGONOFF_TT", "GUI_ACP_GR_FILT"),
];

/// Player colours for statistics bars, those of the eight buttons on the page.
pub const PLAYER_COLORS: [[u8; 3]; 8] = [
    [230, 40, 30],
    [40, 90, 230],
    [40, 190, 50],
    [235, 215, 40],
    [170, 60, 200],
    [240, 140, 30],
    [40, 210, 210],
    [235, 235, 235],
];

/// A control's name without the mark of the add-ons: what came with them, all of the Trojans' own
/// buttons too, is called `AO_GUI_…` where the older parts are called `GUI_…`.
pub fn plain(name: &str) -> &str {
    name.strip_prefix("AO_").filter(|rest| rest.starts_with("GUI_")).unwrap_or(name)
}

/// Strip one of `prefixes` and the `_TT` suffix from a tooltip name.
pub fn abbr<'a>(name: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let rest = plain(name).strip_suffix("_TT")?;
    prefixes.iter().find_map(|p| rest.strip_prefix(p))
}

/// Good id for a tooltip name such as `GUI_CTT_HAMM_TT` (None if not a good).
pub fn good_of_tooltip(name: &str, names: &wusel_formats::gamedata::Names) -> Option<u8> {
    let a = abbr(name, GOOD_PREFIXES)?;
    let (_, g) = GOOD_ABBR.iter().find(|(x, _)| *x == a)?;
    let v = names.g(&format!("GOOD_{g}"));
    (v > 0).then_some(v as u8)
}

/// Settler types for a job tooltip name such as `GUI_JOB_SMITH_TT`.
pub fn jobs_of_tooltip(name: &str, names: &wusel_formats::gamedata::Names) -> Option<Vec<u16>> {
    let a = abbr(name, &["GUI_JOB_"])?;
    let (_, list) = JOB_ABBR.iter().find(|(x, _)| *x == a)?;
    Some(settler_types(list, names))
}

/// What the game's texts call its buildings, settlers and goods, by their
/// symbolic names. Buttons that differ from tribe to tribe give one name with
/// all their words.
pub fn titles(game_dir: &std::path::Path) -> HashMap<String, String> {
    let all = all_titles(game_dir).into_iter().filter(|(_, words)| !words.iter().any(|w| w.0.starts_with(ORNAMENT)));
    let mut titles: HashMap<String, String> = all.map(|(key, words)| (key, words.into_iter().map(|w| w.1).collect::<Vec<_>>().join(" / "))).collect();
    if let Some(texts) = crate::settings::load_texts(game_dir).0 {
        let spells = super::own_names::spell_titles(&texts, &titles);
        titles.extend(spells);
    }
    titles
}

/// Abbreviations of ornamental buildings begin like this, then come the tribe and the number.
const ORNAMENT: &str = "EYECATCH_";
/// The tribes there, with their numbers.
const ORNAMENTS_OF: &[(u8, &str)] = &[(0, "ROM"), (1, "VIK"), (2, "MAY"), (4, "TRO")];

/// Abbreviations of what only one tribe has, and the good that this tribe makes: it alone breeds
/// geese and says "goose farm" to the building where others have pigs.
const OF_ONE_TRIBE: &[(&str, &str)] = &[
    ("SHEEP", "GOOD_SHEEP"),
    ("PIG", "GOOD_PIG"),
    ("GOAT", "GOOD_GOAT"),
    ("GOOSE", "GOOD_GOOSE"),
    ("AMMO", "GOOD_AMMO"),
    ("GUNPO", "GOOD_GUNPOWDER"),
    ("POWDR", "GOOD_GUNPOWDER"),
    ("ARRW", "GOOD_EXPLOSIVEARROW"),
];

/// The words of a tribe that has these goods, for one of [`all_titles`].
pub fn title_of(words: &[(String, String)], tribe: u8, has: impl Fn(&str) -> bool) -> Option<String> {
    let foreign = |abbr: &str| match abbr.strip_prefix(ORNAMENT) {
        Some(of) => !ORNAMENTS_OF.iter().any(|(number, short)| *number == tribe && of.starts_with(short)),
        None => OF_ONE_TRIBE.iter().any(|(of, good)| abbr.starts_with(of) && !has(good)),
    };
    let own: Vec<&str> = words.iter().filter(|w| !foreign(&w.0)).map(|w| w.1.as_str()).collect();
    if own.is_empty() {
        // (whoever shoots with something else makes ammunition, too: the word that fits all of it)
        return words.iter().find(|w| w.0.starts_with("AMMO")).map(|w| w.1.clone());
    }
    Some(own.join(" / "))
}

/// Every word the texts have for each of them, with the abbreviation in the button's name.
pub fn all_titles(game_dir: &std::path::Path) -> HashMap<String, Vec<(String, String)>> {
    let (texts, names) = crate::settings::load_texts(game_dir);
    let mut found: HashMap<String, Vec<(String, String)>> = Default::default();
    let Some(texts) = texts else { return Default::default() };
    for (id, name) in names.iter().enumerate() {
        let text = texts.get(id).trim();
        if text.is_empty() || text.starts_with('<') {
            continue;
        }
        let listed = |prefixes: &[&str], kind: &str, all: &[(&str, &[&str])]| -> Vec<String> {
            let list = abbr(name, prefixes).and_then(|a| all.iter().find(|(x, _)| *x == a)).map_or(&[][..], |l| l.1);
            list.iter().map(|n| format!("{kind}_{n}")).collect()
        };
        let good = abbr(name, GOOD_PREFIXES).and_then(|a| GOOD_ABBR.iter().find(|(x, _)| *x == a)).map(|g| format!("GOOD_{}", g.1));
        let of = [listed(BUILD_PREFIXES, "BUILDING", BUILD_BUTTONS), listed(&["GUI_JOB_"], "SETTLER", JOB_ABBR)].concat();
        let short = [BUILD_PREFIXES, &["GUI_JOB_"][..], GOOD_PREFIXES].iter().find_map(|p| abbr(name, p)).unwrap_or_default();
        let ornament = ornament(short).map(|o| format!("BUILDING_{o}"));
        for key in of.into_iter().chain(good).chain(ornament) {
            let words = found.entry(key).or_default();
            if !words.iter().any(|w| w.1 == text) {
                words.push((short.to_string(), text.to_string()));
            }
        }
    }
    found
}

pub fn settler_types(list: &[&str], names: &wusel_formats::gamedata::Names) -> Vec<u16> {
    list.iter()
        .map(|s| names.g(&format!("SETTLER_{s}")))
        .filter(|&v| v > 0)
        .map(|v| v as u16)
        .collect()
}

/// Build pages: container → (building type, finished-count control, "+N
/// construction sites" control) and the page's three cost controls
/// (boards, stone, gold).
pub const BUILD_COUNTERS: &[(usize, &[(u16, u16, u16)], [u16; 3])] = &[
    (9, &[(1, 380, 389), (2, 376, 388), (3, 374, 387), (4, 378, 390), (14, 402, 403),
        (40, 386, 393), (41, 384, 391), (42, 385, 392)], [398, 399, 400]),
    (10, &[(15, 477, 487), (16, 475, 486), (17, 479, 488), (18, 496, 497), (19, 483, 489),
        (20, 485, 491), (21, 484, 490), (22, 493, 494), (25, 2902, 2903)], [502, 503, 504]),
    (11, &[(5, 447, 448), (6, 437, 443), (7, 438, 444), (8, 439, 445), (9, 429, 440),
        (10, 449, 450), (11, 433, 442), (12, 431, 441), (35, 2033, 2034), (36, 452, 453),
        (37, 454, 455), (38, 2896, 2897), (39, 2898, 2899), (81, 2878, 2879), (82, 2874, 2875)],
        [459, 460, 461]),
    (12, &[(13, 542, 550), (31, 549, 553), (32, 554, 555), (33, 544, 551), (34, 546, 552),
        (43, 559, 560), (44, 561, 562)], [567, 568, 569]),
    (13, &[(23, 527, 528), (24, 510, 519), (27, 515, 521), (28, 514, 520), (45, 523, 524),
        (46, 508, 518), (47, 506, 517), (48, 516, 522)], [530, 531, 532]),
    (ORNAMENTS, &[(64, 677, 686), (65, 675, 685), (66, 673, 684), (67, 693, 694), (68, 683, 689),
        (69, 681, 687), (70, 682, 688), (71, 691, 692), (72, 696, 697), (73, 708, 709), (74, 710, 711),
        (75, 712, 713)], [702, 703, 704]),
];

/// In-game GUI image of a building's "house button" per tribe (Roman,
/// Viking, Maya, Dark, Trojan), used by the goods distribution page (the
/// original's GetGuiHouseButtonID); 0 = none.
pub const HOUSE_BUTTONS: &[(u16, [u16; 5])] = &[
    (3, [0, 789, 0, 0, 789]),
    (9, [838, 854, 859, 838, 832]),
    (10, [836, 863, 861, 836, 776]),
    (12, [835, 864, 862, 835, 773]),
    (13, [837, 862, 860, 837, 790]),
    (14, [849, 869, 881, 849, 861]),
    (15, [807, 829, 875, 807, 817]),
    (16, [812, 836, 872, 812, 802]),
    (17, [815, 839, 868, 815, 787]),
    (18, [847, 865, 863, 847, 866]),
    (19, [841, 857, 856, 841, 853]),
    (20, [842, 858, 855, 842, 856]),
    (21, [843, 859, 853, 843, 872]),
    (22, [845, 860, 807, 845, 882]),
    (23, [850, 870, 882, 850, 877]),
    (28, [822, 850, 865, 822, 770]),
    (35, [844, 844, 844, 844, 844]),
    (36, [864, 864, 864, 864, 864]),
    (37, [785, 785, 785, 785, 785]),
    (38, [845, 845, 845, 845, 845]),
    (39, [861, 861, 861, 861, 861]),
    (77, [840, 856, 857, 840, 846]),
    (79, [839, 855, 858, 839, 835]),
    (81, [1025, 1025, 1025, 1025, 1025]),
    (82, [1022, 1022, 1022, 1022, 1022]),
];

/// Context-panel house picture per building type: (normal, site) image
/// for Roman, Viking, Maya, Trojan (the original's
/// GetGuiHouseImageID); the Dark Tribe uses the Roman column.
pub const HOUSE_IMAGES: &[(u16, [(u16, u16); 4])] = &[
    (1, [(898, 939), (889, 937), (901, 950), (928, 929)]),
    (2, [(890, 937), (887, 945), (903, 959), (974, 975)]),
    (3, [(895, 956), (893, 930), (898, 943), (940, 941)]),
    (4, [(897, 950), (876, 925), (902, 937), (950, 951)]),
    (5, [(901, 962), (875, 917), (920, 930), (966, 967)]),
    (6, [(889, 936), (881, 946), (891, 960), (907, 908)]),
    (7, [(899, 942), (888, 940), (923, 954), (919, 920)]),
    (8, [(911, 954), (900, 929), (909, 941), (944, 945)]),
    (9, [(912, 961), (901, 935), (910, 948), (930, 931)]),
    (10, [(883, 929), (886, 953), (896, 967), (893, 894)]),
    (11, [(888, 935), (882, 947), (892, 961), (905, 906)]),
    (12, [(923, 928), (913, 954), (925, 968), (891, 892)]),
    (13, [(882, 934), (884, 948), (894, 962), (903, 904)]),
    (14, [(907, 949), (896, 924), (905, 936), (952, 953)]),
    (15, [(917, 941), (906, 939), (917, 953), (921, 922)]),
    (16, [(891, 946), (880, 944), (890, 958), (909, 910)]),
    (17, [(896, 933), (885, 949), (895, 963), (901, 902)]),
    (18, [(982, 983), (957, 958), (893, 934), (956, 957)]),
    (19, [(909, 952), (898, 927), (907, 939), (948, 978)]),
    (20, [(908, 951), (897, 926), (906, 938), (979, 949)]),
    (21, [(905, 947), (894, 921), (922, 932), (960, 961)]),
    (22, [(900, 918), (874, 956), (918, 929), (968, 969)]),
    (23, [(903, 963), (879, 918), (921, 931), (964, 965)]),
    (24, [(922, 930), (912, 952), (916, 966), (895, 896)]),
    (25, [(914, 871), (914, 871), (914, 871), (914, 871)]),
    (26, [(904, 964), (883, 920), (886, 928), (962, 963)]),
    (27, [(916, 943), (907, 941), (914, 955), (917, 918)]),
    (28, [(924, 927), (915, 955), (926, 969), (889, 890)]),
    (30, [(915, 887), (905, 916), (913, 952), (924, 925)]),
    (31, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (32, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (33, [(913, 938), (903, 936), (911, 949), (976, 977)]),
    (34, [(906, 948), (895, 923), (904, 935), (954, 955)]),
    (35, [(902, 965), (902, 965), (902, 965), (902, 965)]),
    (36, [(927, 970), (927, 970), (927, 970), (927, 970)]),
    (37, [(889, 933), (889, 933), (889, 933), (889, 933)]),
    (38, [(911, 873), (911, 873), (911, 873), (911, 873)]),
    (39, [(902, 922), (902, 922), (902, 922), (902, 922)]),
    (40, [(886, 959), (892, 933), (900, 946), (934, 935)]),
    (41, [(885, 958), (891, 932), (899, 945), (936, 937)]),
    (42, [(884, 957), (890, 931), (897, 944), (938, 939)]),
    (43, [(910, 953), (899, 928), (908, 940), (946, 947)]),
    (44, [(921, 931), (910, 951), (924, 965), (897, 898)]),
    (45, [(914, 940), (904, 938), (912, 951), (926, 927)]),
    (46, [(894, 944), (872, 942), (884, 956), (913, 914)]),
    (47, [(919, 945), (908, 943), (915, 957), (911, 912)]),
    (48, [(920, 932), (909, 950), (919, 964), (899, 900)]),
    (52, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (53, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (54, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (55, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (56, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (57, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (58, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (59, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (60, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (61, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (62, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (63, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (64, [(572, 572), (572, 572), (572, 572), (619, 619)]),
    (65, [(574, 574), (574, 574), (574, 574), (620, 620)]),
    (66, [(573, 573), (573, 573), (573, 573), (621, 621)]),
    (67, [(576, 576), (576, 576), (576, 576), (622, 622)]),
    (68, [(575, 575), (575, 575), (575, 575), (623, 623)]),
    (69, [(578, 578), (578, 578), (578, 578), (624, 624)]),
    (70, [(577, 577), (577, 577), (577, 577), (625, 625)]),
    (71, [(579, 579), (579, 579), (579, 579), (626, 626)]),
    (72, [(580, 580), (580, 580), (580, 580), (627, 627)]),
    (73, [(581, 581), (581, 581), (581, 581), (628, 628)]),
    (74, [(582, 582), (582, 582), (582, 582), (629, 629)]),
    (75, [(583, 583), (583, 583), (583, 583), (630, 630)]),
    (76, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (77, [(893, 955), (877, 919), (887, 942), (942, 943)]),
    (78, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (79, [(892, 960), (878, 934), (888, 947), (932, 933)]),
    (81, [(970, 971), (970, 971), (970, 971), (970, 971)]),
    (82, [(972, 973), (972, 973), (972, 973), (972, 973)]),
];

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn each_tribe_has_its_own_word_for_a_building() {
        let word = |a: &str, w: &str| (a.to_owned(), w.to_owned());
        let ranch = [word("GOOSE", "Goose Farm"), word("GOATF", "Goat Ranch"), word("PIGF", "Pig Ranch")];
        assert_eq!(title_of(&ranch, 1, |g| g == "GOOD_PIG").as_deref(), Some("Pig Ranch"));
        assert_eq!(title_of(&ranch, 0, |_| false), None);
        assert_eq!(title_of(&[word("SAWMI", "Sawmill")], 0, |_| false).as_deref(), Some("Sawmill"));
        let second = [word("EYECATCH_TRO02", "Mosaic"), word("EYECATCH_ROM02", "Monument")];
        assert_eq!(title_of(&second, 0, |_| true).as_deref(), Some("Monument"));
        assert_eq!(title_of(&second, 4, |_| true).as_deref(), Some("Mosaic"));
        assert_eq!(title_of(&second, 9, |_| true), None);
        let ammo = [word("ARRW", "Arrow Maker"), word("AMMO", "Ammunition Maker"), word("GUNPO", "Powder Maker")];
        assert_eq!(title_of(&ammo, 4, |g| g == "GOOD_EXPLOSIVEARROW").as_deref(), Some("Arrow Maker"));
        assert_eq!(title_of(&ammo, 5, |_| false).as_deref(), Some("Ammunition Maker"));
    }
}
