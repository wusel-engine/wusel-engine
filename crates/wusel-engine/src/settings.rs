//! Player settings kept between runs, in two files:
//! - the machine's (`settings.cfg` under `paths::user_dir`): language,
//!   volumes, fullscreen, controllers, the active preset (options.rs),
//!   updates, what's new, crash reports, whether the first-launch screen
//!   and the intro were seen;
//! - the player's (`options.cfg` in `Platform::save_dir`, one per
//!   account where the platform has accounts): extended tooltips, messages, scrolling, autosave
//!   interval, last campaign difficulty, videos (`ACCOUNT_KEYS`).
//!
//! The file is a plain `key = value` list. Unknown keys are ignored, so
//! older and newer versions can share it.

use crate::replay::space;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use wusel_formats::home;

/// When a newer version takes the place of this one. The numbers are those in the file, where older
/// versions know only "off" and "on".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Updates {
    Off = 0,
    /// The newest is loaded before the menu opens, and starts at once.
    #[default]
    Before = 1,
    /// It is loaded beside the menu, and the next start takes it.
    Beside = 2,
    /// Nothing is loaded before somebody says so.
    Ask = 3,
}

impl Updates {
    pub fn of(n: i64) -> Updates {
        [Updates::Off, Updates::Before, Updates::Beside, Updates::Ask].into_iter().find(|u| *u as i64 == n).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Text language number.
    pub language: u32,
    /// Effect / music volume 0..100 (0 = off) and the user MP3 folder.
    /// `None` = not chosen yet: the installation's `GameSettings.cfg`.
    pub fx: Option<u8>,
    pub music: Option<u8>,
    /// How loud work is among the effects, 0..100.
    pub work: Option<u8>,
    pub user_mp3: Option<bool>,
    /// The device to hear with; `None`: as the system says.
    pub sound_output: Option<wusel_sound::device::Output>,
    /// The interface to draw with (a word of the option `graphics`); empty: as the system says.
    pub graphics: String,
    /// A value of the option `drawing`.
    pub drawing: u8,
    /// Those with which a start got nowhere, see `interface`.
    pub graphics_failed: Vec<String>,
    /// Scroll the map when the pointer touches the window edge
    /// (`BorderScroll`), and how fast (0..100, the options slider).
    pub border_scroll: bool,
    pub scroll_speed: u8,
    /// Message filter (`MsgLevelMask`), all on by default.
    pub msg_mask: u32,
    /// Which finds of geologists are worth a message (`warnings::Wishes`).
    pub message_finds: u16,
    /// Campaign difficulty chosen in the menus: 0 easy, 1 normal/hard.
    pub difficulty: u8,
    /// Play the cut-scenes.
    pub show_videos: bool,
    /// The start-up videos (logos, pre-intro) were shown once; later
    /// starts go straight to the menu.
    pub intro_seen: bool,
    /// Start fullscreen (F11 / a controller's Back button toggles it).
    /// `None` = the launcher's choice (`Platform::defaults`), else fullscreen.
    pub fullscreen: Option<bool>,
    /// Send crash reports (on unless switched off).
    pub crash_reports: bool,
    /// So many days a match stays, one of `replay::space::DAYS`. `None`: nobody has said so yet, and nothing goes.
    pub match_days: Option<u32>,
    /// The room for the matches of each game, one of `replay::space::ROOM`.
    pub match_room: u32,
    /// Tell of the Warpzone build where one opens or joins a match, until it is refused.
    pub offer_warpzone: bool,
    /// Matches over the internet through the platform's service, if it has one.
    pub online_service: bool,
    /// What the copy in use of a game lacks is read from another one (`wusel_match::lends`).
    pub join_copies: bool,
    /// The active options preset (`options::Preset::id`).
    pub preset: String,
    /// Game controllers act as a mouse (pad.rs).
    pub controller: bool,
    pub auto_updates: Updates,
    /// Test versions, too, not only finished ones.
    pub test_versions: bool,
    /// Show what changed after an update.
    pub show_changelog: bool,
    /// The version whose changes the player has seen.
    pub last_seen_version: Option<String>,
    /// The first-launch screen (updates, what's new, crash reports) was shown.
    pub first_launch_done: bool,
    /// Whoever had a build from before there was only one has been told so, or never had one.
    pub told_one: bool,
    /// The built-in preset of all campaigns: 0 Vanilla (exactly the
    /// original), 1 Classic, 2 Modern.
    pub campaign_preset: u8,
    /// The map of the last free game.
    pub last_map: Option<PathBuf>,
    /// The tribe played last (`s4-1`), for looks of the menu that show it.
    pub last_tribe: Option<String>,
    /// Where the window with the statistics stands over a match (`wusel_menu::world::Window`), and
    /// that Settlers IV opens it at once in place of its small one.
    pub statistics_spot: Option<(f32, f32)>,
    pub statistics_large: bool,
    /// While a match goes on it is small, and where it is then.
    pub statistics_small: bool,
    pub statistics_small_spot: Option<(f32, f32)>,
    /// What the small map of Settlers IV shows, as the player left it (the bits of its buttons).
    pub map_marks: Option<u8>,
    /// How much is to be seen of the bar with messages and chat of Settlers IV, as the player left
    /// it: a place in `BAR`.
    pub message_bar: u8,
    /// Where the one window with them stands, if somebody has moved it: parts of the way it can go.
    pub chat_spot: Option<(f32, f32)>,
    /// How large somebody has drawn it: as parts of the room beside the panel and of the height of the screen.
    pub chat_size: Option<(f32, f32)>,
    /// What stands below the side panel of Settlers IV if it has fewer pages (ui/below.rs).
    pub panel_below: String,
    /// The original game (`s4`) whose menu was chosen last, for those who want the original ones.
    pub original: Option<String>,
    /// Its menu also has the campaigns, maps and tribes of the other games.
    pub guests: bool,
    /// What works but is still being tried out is offered, too.
    pub experimental: bool,
    /// Widelands is offered beside the others. `None`: nobody has said yet, see `home::gather::settle_widelands`.
    pub widelands: Option<bool>,
    /// Folders of games the player has chosen, by tag (`s2`).
    pub folders: BTreeMap<String, PathBuf>,
    /// The numbers a player has an eye on in a match, by the tag of the game (glance.rs).
    pub counters: BTreeMap<String, String>,
    /// How large everything on the pages is: a value of the option `menu_size`.
    pub menu_size: u8,
    /// Which screen the game is on (0: the system chooses), and the pointer stays in the window during a match.
    pub screen: u8,
    pub keep_pointer: bool,
    /// For people who mix up some colours: a value of the option `colour_filter`.
    pub colour_filter: u8,
    /// What is planned for nothing stands beside the numbers of goods.
    pub show_free: bool,
    /// What the player has chosen for this screen, whatever the preset: see `options::place`.
    pub own: BTreeMap<String, String>,
}

/// Folded up, open, large.
const BAR: [&str; 4] = ["folded", "open", "large", "closed"];

/// The words for it.
const SIZES: [&str; 4] = ["small", "normal", "large", "largest"];
const DRAWINGS: [&str; 3] = ["itself", "best", "simple"];
const FILTERS: [&str; 3] = ["off", "red-green", "blue-yellow"];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: launcher_language().unwrap_or_else(system_language),
            fx: None,
            music: None,
            work: None,
            user_mp3: None,
            sound_output: None,
            graphics: String::new(),
            drawing: 0,
            graphics_failed: Vec::new(),
            border_scroll: false,
            scroll_speed: 50,
            msg_mask: u32::MAX,
            message_finds: crate::warnings::MINES,
            difficulty: 0,
            show_videos: true,
            intro_seen: false,
            fullscreen: None,
            crash_reports: true,
            match_days: None,
            match_room: space::ROOM[0],
            offer_warpzone: true,
            online_service: true,
            join_copies: true,
            preset: crate::options::DEFAULT.into(),
            controller: true,
            auto_updates: Updates::default(),
            test_versions: false,
            show_changelog: true,
            last_seen_version: None,
            first_launch_done: false,
            told_one: false,
            campaign_preset: crate::options::RECOMMENDED as u8,
            last_map: None,
            last_tribe: None,
            statistics_spot: None,
            statistics_large: false,
            statistics_small: false,
            statistics_small_spot: None,
            map_marks: None,
            message_bar: 0,
            chat_spot: None,
            chat_size: None,
            panel_below: String::new(),
            original: None,
            guests: false,
            experimental: false,
            widelands: None,
            folders: BTreeMap::new(),
            counters: BTreeMap::new(),
            menu_size: 1,
            screen: 0,
            keep_pointer: false,
            colour_filter: 0,
            show_free: false,
            own: BTreeMap::new(),
        }
    }
}

/// Languages of our own texts, then the others with a text file in the History Edition of
/// Settlers IV: number, name. What a game or we do not have in one is there in English.
pub const LANGUAGES: &[(u32, &str)] = &[
    (0, "English"),
    (1, "Deutsch"),
    (2, "Français"),
    (3, "Español"),
    (16, "Русский"),
    (7, "简体中文"),
    (5, "Polski"),
    (4, "Italiano"),
    (6, "Korean"),
    (8, "Svenska"),
    (9, "Dansk"),
    (10, "Norsk"),
    (11, "Magyar"),
    (12, "Hebrew"),
    (13, "Čeština"),
    (18, "Japanese"),
];

/// Language number of the user's locale (`LC_ALL`/`LC_MESSAGES`/`LANG`, else what Windows or macOS
/// says), mapped like the original maps the Windows locale.
fn system_language() -> u32 {
    // (tests say what they expect in English, on every computer)
    if cfg!(test) {
        return language_for("en");
    }
    let told = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty());
    language_for(&told.or_else(system_locale).unwrap_or_default())
}

/// The language in which Windows itself talks to the player, such as `de-DE`.
#[cfg(windows)]
fn system_locale() -> Option<String> {
    const NAMES: u32 = 8;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, names: *mut u16, length: *mut u32) -> i32;
    }
    let (mut count, mut names) = (0, [0; 256]);
    let mut length = names.len() as u32;
    // SAFETY: it writes no more than `length` letters
    let found = unsafe { GetUserPreferredUILanguages(NAMES, &mut count, names.as_mut_ptr(), &mut length) } != 0 && count > 0;
    let first = names.iter().copied().take_while(|c| *c != 0);
    found.then(|| char::decode_utf16(first).filter_map(Result::ok).collect())
}

/// (a program that was not started from a terminal has no `LANG` there)
#[cfg(target_os = "macos")]
fn system_locale() -> Option<String> {
    let said = std::process::Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLocale"]).output().ok()?;
    String::from_utf8(said.stdout).ok()
}

#[cfg(not(any(windows, target_os = "macos")))]
fn system_locale() -> Option<String> {
    None
}

/// Text language number for a locale or language tag (`de_DE.UTF-8`, `pt-BR`).
fn language_for(loc: &str) -> u32 {
    let loc = loc.to_ascii_uppercase();
    let code = loc.get(..2).unwrap_or("");
    match code {
        "DE" => 1,
        "FR" => 2,
        "ES" => 3,
        "IT" => 4,
        "PL" => 5,
        "KO" => 6,
        "ZH" => 7,
        "SV" => 8,
        "DA" => 9,
        "NO" | "NB" | "NN" => 10,
        "HU" => 11,
        "HE" => 12,
        "CS" => 13,
        "FI" => 14,
        "RU" => 16,
        "TH" => 17,
        "JA" => 18,
        _ => 0,
    }
}

fn path() -> PathBuf {
    crate::paths::set_in(crate::paths::user_dir()).join("settings.cfg")
}

fn account_path() -> PathBuf {
    crate::paths::set_in(crate::platform::get().save_dir()).join("options.cfg")
}

/// After so many minutes of a match it is saved by itself, in every game.
pub const AUTOSAVE_MINUTES: u32 = 10;

/// The keys kept per player (the rest are the machine's).
const ACCOUNT_KEYS: &[&str] = &[
    "border_scroll",
    "scroll_speed",
    "message_filter",
    "message_finds",
    "difficulty",
    "show_videos",
];

fn is_account_key(k: &str) -> bool {
    ACCOUNT_KEYS.contains(&k)
}

static CURRENT: Mutex<Option<Arc<Settings>>> = Mutex::new(None);

impl Settings {
    #[cfg(test)]
    pub fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        s.read(text, |_| true);
        s
    }

    /// Take the values of `text` whose key passes `keep`.
    fn read(&mut self, text: &str, keep: impl Fn(&str) -> bool) {
        let s = self;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            if !keep(k) {
                continue;
            }
            let num = v.parse::<i64>().ok();
            let flag = num.map(|n| n != 0);
            match k {
                "language" => s.language = num.map_or(s.language, |n| n.clamp(0, 18) as u32),
                "fx_volume" => s.fx = num.map(|n| n.clamp(0, 100) as u8),
                "music_volume" => s.music = num.map(|n| n.clamp(0, 100) as u8),
                "work_volume" => s.work = num.map(|n| n.clamp(0, 100) as u8),
                "user_mp3" => s.user_mp3 = flag,
                "graphics" => s.graphics = v.into(),
                "drawing" => s.drawing = DRAWINGS.iter().position(|w| *w == v).unwrap_or(0) as u8,
                "graphics_failed" => s.graphics_failed = v.split_whitespace().map(Into::into).collect(),
                "sound_output" => s.sound_output = Some(wusel_sound::device::Output { id: v.into(), name: v.into() }),
                "sound_output_name" => {
                    if let Some(o) = &mut s.sound_output {
                        o.name = v.into();
                    }
                }
                "show_free" => s.show_free = flag.unwrap_or(s.show_free),
                "border_scroll" => s.border_scroll = flag.unwrap_or(s.border_scroll),
                "scroll_speed" => s.scroll_speed = num.map_or(s.scroll_speed, |n| n.clamp(0, 100) as u8),
                "message_filter" => s.msg_mask = num.map_or(s.msg_mask, |n| n as u32),
                "message_finds" => s.message_finds = num.map_or(s.message_finds, |n| n as u16),
                "difficulty" => s.difficulty = num.map_or(s.difficulty, |n| n.clamp(0, 1) as u8),
                "show_videos" => s.show_videos = flag.unwrap_or(s.show_videos),
                "intro_seen" => s.intro_seen = flag.unwrap_or(s.intro_seen),
                "fullscreen" => s.fullscreen = flag.or(s.fullscreen),
                "crash_reports" => s.crash_reports = flag.unwrap_or(s.crash_reports),
                "match_days" => s.match_days = space::DAYS.into_iter().find(|d| num == Some((*d).into())),
                "match_room" => s.match_room = space::ROOM.into_iter().find(|r| num == Some((*r).into())).unwrap_or(s.match_room),
                "offer_warpzone" => s.offer_warpzone = flag.unwrap_or(s.offer_warpzone),
                "online_service" => s.online_service = flag.unwrap_or(s.online_service),
                "join_copies" => s.join_copies = flag.unwrap_or(s.join_copies),
                "preset" => {
                    let id: String = v.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(40).collect();
                    if !id.is_empty() {
                        s.preset = id;
                    }
                }
                "controller" => s.controller = flag.unwrap_or(s.controller),
                "auto_updates" => s.auto_updates = num.map_or(s.auto_updates, Updates::of),
                "test_versions" => s.test_versions = num.is_some_and(|n| n != 0),
                "show_changelog" => s.show_changelog = flag.unwrap_or(s.show_changelog),
                "last_seen_version" => s.last_seen_version = clean_version(v),
                "first_launch_done" => s.first_launch_done = flag.unwrap_or(s.first_launch_done),
                "told_one" => s.told_one = flag.unwrap_or(s.told_one),
                "campaign_preset" => s.campaign_preset = num.map_or(s.campaign_preset, |n| n.clamp(0, 2) as u8),
                "last_map" => s.last_map = (!v.is_empty()).then(|| home::read(Path::new(v))),
                "menu_size" => s.menu_size = SIZES.iter().position(|w| *w == v).map_or(s.menu_size, |n| n as u8),
                "screen" => s.screen = num.map_or(s.screen, |n| n.clamp(0, 4) as u8),
                "keep_pointer" => s.keep_pointer = flag.unwrap_or(s.keep_pointer),
                "colour_filter" => s.colour_filter = FILTERS.iter().position(|w| *w == v).unwrap_or(0) as u8,
                "last_tribe" => s.last_tribe = (!v.is_empty()).then(|| v.into()),
                "statistics_spot" | "statistics_small_spot" | "chat_spot" | "chat_size" => {
                    let part = |t: &str| t.trim().parse::<f32>().ok().filter(|p| (0.0..=1.0).contains(p));
                    let spot = v.split_once(' ').and_then(|(x, y)| part(x).zip(part(y)));
                    *(match k {
                        "statistics_spot" => &mut s.statistics_spot,
                        "chat_spot" => &mut s.chat_spot,
                        "chat_size" => &mut s.chat_size,
                        _ => &mut s.statistics_small_spot,
                    }) = spot;
                }
                "statistics_small" => s.statistics_small = v == "1",
                "statistics_large" => s.statistics_large = v == "1",
                "map_marks" => s.map_marks = v.parse().ok().filter(|m| *m < 16),
                "message_bar" => s.message_bar = BAR.iter().position(|w| *w == v).unwrap_or(0) as u8,
                "panel_below" => s.panel_below = v.into(),
                "original" => s.original = (!v.is_empty()).then(|| v.into()),
                "guests" => s.guests = flag.unwrap_or(s.guests),
                "experimental" => s.experimental = flag.unwrap_or(s.experimental),
                "widelands" => s.widelands = flag.or(s.widelands),
                _ => {
                    if let Some(tag) = k.strip_prefix("folder_").filter(|_| !v.is_empty()) {
                        s.folders.insert(tag.into(), home::read(Path::new(v)));
                    }
                    // (empty: only the time)
                    if let Some(game) = k.strip_prefix("counters_") {
                        s.counters.insert(game.into(), v.into());
                    }
                    if let Some(option) = k.strip_prefix("own_").filter(|_| !v.is_empty()) {
                        s.own.insert(option.into(), v.into());
                    }
                }
            }
        }
        s.one_ground();
    }

    /// The HD ground had kinds of its own once ([`wusel_options::text::former_ground`]); whoever had chosen
    /// one saw it with every preset.
    fn one_ground(&mut self) {
        let Some((on, kind)) = self.own.get("hd_ground").and_then(|word| wusel_options::text::former_ground(word)) else { return };
        self.own.insert("hd_ground".into(), u8::from(on).to_string());
        for place in ["ground_set", "vanilla_ground_set"] {
            self.own.extend(kind.map(|word| (place.into(), word.into())));
        }
    }

    #[cfg(test)]
    pub fn to_text(&self) -> String {
        self.text("# Wusel Engine settings\n", |_| true)
    }

    /// The `key = value` lines whose key passes `keep`.
    fn text(&self, head: &str, keep: impl Fn(&str) -> bool) -> String {
        let mut out = String::from(head);
        let mut kv = |k: &str, v: String| {
            if keep(k) {
                out.push_str(&format!("{k} = {v}\n"))
            }
        };
        kv("language", self.language.to_string());
        if let Some(v) = self.fx {
            kv("fx_volume", v.to_string());
        }
        if let Some(v) = self.music {
            kv("music_volume", v.to_string());
        }
        if let Some(v) = self.work {
            kv("work_volume", v.to_string());
        }
        if let Some(v) = self.user_mp3 {
            kv("user_mp3", (v as u8).to_string());
        }
        // (the name after it: read in this order)
        if self.drawing > 0 {
            kv("drawing", DRAWINGS[usize::from(self.drawing).min(DRAWINGS.len() - 1)].into());
        }
        if !self.graphics.is_empty() {
            kv("graphics", self.graphics.clone());
        }
        if !self.graphics_failed.is_empty() {
            kv("graphics_failed", self.graphics_failed.join(" "));
        }
        if let Some(o) = &self.sound_output {
            kv("sound_output", o.id.clone());
            kv("sound_output_name", o.name.clone());
        }
        kv("show_free", (self.show_free as u8).to_string());
        kv("border_scroll", (self.border_scroll as u8).to_string());
        kv("scroll_speed", self.scroll_speed.to_string());
        kv("message_filter", self.msg_mask.to_string());
        kv("message_finds", self.message_finds.to_string());
        kv("difficulty", self.difficulty.to_string());
        kv("show_videos", (self.show_videos as u8).to_string());
        kv("intro_seen", (self.intro_seen as u8).to_string());
        if let Some(v) = self.fullscreen {
            kv("fullscreen", (v as u8).to_string());
        }
        kv("crash_reports", (self.crash_reports as u8).to_string());
        if let Some(days) = self.match_days {
            kv("match_days", days.to_string());
        }
        kv("match_room", self.match_room.to_string());
        kv("offer_warpzone", (self.offer_warpzone as u8).to_string());
        kv("online_service", (self.online_service as u8).to_string());
        kv("join_copies", (self.join_copies as u8).to_string());
        kv("preset", self.preset.clone());
        kv("controller", (self.controller as u8).to_string());
        kv("auto_updates", (self.auto_updates as u8).to_string());
        kv("test_versions", (self.test_versions as u8).to_string());
        kv("show_changelog", (self.show_changelog as u8).to_string());
        kv("guests", (self.guests as u8).to_string());
        kv("experimental", (self.experimental as u8).to_string());
        if let Some(on) = self.widelands {
            kv("widelands", (on as u8).to_string());
        }
        if let Some(v) = &self.last_seen_version {
            kv("last_seen_version", v.clone());
        }
        kv("first_launch_done", (self.first_launch_done as u8).to_string());
        if self.told_one {
            kv("told_one", "1".into());
        }
        kv("campaign_preset", self.campaign_preset.to_string());
        // (a line break in a name would be a line of its own here)
        // what lies beside the program moves with it
        let line = |p: &PathBuf| home::written(p).to_str().filter(|p| !p.contains(['\n', '\r'])).map(str::to_owned);
        if let Some(v) = self.last_map.as_ref().and_then(line) {
            kv("last_map", v);
        }
        if let Some(v) = &self.last_tribe {
            kv("last_tribe", v.clone());
        }
        for (key, spot) in [("statistics_spot", self.statistics_spot), ("statistics_small_spot", self.statistics_small_spot), ("chat_spot", self.chat_spot), ("chat_size", self.chat_size)] {
            if let Some((x, y)) = spot {
                kv(key, format!("{x:.4} {y:.4}"));
            }
        }
        if self.statistics_small {
            kv("statistics_small", "1".into());
        }
        if self.statistics_large {
            kv("statistics_large", "1".into());
        }
        if let Some(v) = self.map_marks {
            kv("map_marks", v.to_string());
        }
        if let Some(v) = BAR.get(usize::from(self.message_bar)).filter(|_| self.message_bar > 0) {
            kv("message_bar", (*v).to_string());
        }
        if !self.panel_below.is_empty() {
            kv("panel_below", self.panel_below.clone());
        }
        if let Some(v) = &self.original {
            kv("original", v.clone());
        }
        kv("menu_size", SIZES[usize::from(self.menu_size).min(SIZES.len() - 1)].into());
        kv("screen", self.screen.to_string());
        kv("keep_pointer", (self.keep_pointer as u8).to_string());
        kv("colour_filter", FILTERS[usize::from(self.colour_filter).min(FILTERS.len() - 1)].into());
        for (tag, folder) in &self.folders {
            if let Some(v) = line(folder) {
                kv(&format!("folder_{tag}"), v);
            }
        }
        for (game, all) in &self.counters {
            kv(&format!("counters_{game}"), all.clone());
        }
        for (option, word) in &self.own {
            kv(&format!("own_{option}"), word.clone());
        }
        out
    }

    /// The settings that follow the player's account to other machines
    /// (cloud.rs): not the display, volumes or this machine's state.
    pub fn portable(&self) -> serde_json::Value {
        serde_json::json!({
            "language": self.language,
            "border_scroll": self.border_scroll,
            "scroll_speed": self.scroll_speed,
            "message_filter": self.msg_mask,
            "message_finds": self.message_finds,
            "difficulty": self.difficulty,
            "show_videos": self.show_videos,
        })
    }

    pub fn apply_portable(&mut self, v: &serde_json::Value) {
        let n = |k: &str| v.get(k).and_then(|x| x.as_u64());
        let b = |k: &str| v.get(k).and_then(|x| x.as_bool());
        if let Some(x) = n("language") {
            self.language = x.min(18) as u32;
        }
        if let Some(x) = b("border_scroll") {
            self.border_scroll = x;
        }
        if let Some(x) = n("scroll_speed") {
            self.scroll_speed = x.min(100) as u8;
        }
        if let Some(x) = n("message_filter") {
            self.msg_mask = x as u32;
        }
        if let Some(x) = n("message_finds") {
            self.message_finds = x as u16;
        }
        if let Some(x) = n("difficulty") {
            self.difficulty = x.min(1) as u8;
        }
        if let Some(x) = b("show_videos") {
            self.show_videos = x;
        }
    }

    /// Apply the stored volumes to audio settings (unset ones stay).
    pub fn audio(&self, mut a: crate::audio::Settings) -> crate::audio::Settings {
        // the volumes a launcher set for all its games; the player's own
        // choice in this game (below) still wins
        if let Some((master, fx, music)) = crate::platform::get().defaults().volumes {
            a.master = master;
            a.fx = fx;
            a.music = music;
        }
        if let Some(v) = self.fx {
            a.fx = v;
        }
        if let Some(v) = self.music {
            a.music = v;
        }
        if let Some(v) = self.work {
            a.work = v;
        }
        if let Some(v) = self.user_mp3 {
            a.user_mp3 = v;
        }
        a
    }
}

/// The launcher's language as a text language number, if it chose one.
fn launcher_language() -> Option<u32> {
    crate::platform::get().defaults().language.filter(|l| !l.is_empty()).map(|l| language_for(&l))
}

/// Crash reports may be sent (the player can switch them off). Never waits: a crash may come before
/// the settings are read, or while they are in use. The file says it then.
pub fn crash_reports_on() -> bool {
    let known = CURRENT.try_lock().ok().and_then(|c| c.as_ref().map(|s| s.crash_reports));
    known.unwrap_or_else(|| crash_reports_in(&crate::paths::text_of(&path())))
}

/// Somebody has been through the first start. Never waits, either.
pub fn has_begun() -> bool {
    let known = CURRENT.try_lock().ok().and_then(|c| c.as_ref().map(|s| s.first_launch_done));
    known.unwrap_or_else(|| has_begun_in(&crate::paths::text_of(&path())))
}

fn has_begun_in(file: &str) -> bool {
    let mut s = Settings::default();
    s.read(file, |k| k == "first_launch_done");
    s.first_launch_done
}

fn crash_reports_in(file: &str) -> bool {
    let mut s = Settings::default();
    s.read(file, |k| k == "crash_reports");
    s.crash_reports
}

/// The settings a crash report names: the preset and the options that
/// differ from it (`key=value`).
pub fn report_summary() -> String {
    crate::options::summary()
}

/// When the engine installs updates by itself (never where the platform does, nor when it was started
/// without them).
pub fn updates() -> Updates {
    if crate::platform::get().manages_updates() || crate::updater::is_left_out() { Updates::Off } else { get().auto_updates }
}

/// Whether test versions are wanted, too. They are for whoever asks for experimental things, and for nobody else.
pub fn test_versions() -> bool {
    let s = get();
    s.test_versions && s.experimental && !crate::platform::get().manages_updates()
}

/// Show what changed after an update.
pub fn changelog_on() -> bool {
    get().show_changelog
}

/// The version whose changes the player has seen (none yet: a new player).
pub fn last_seen_version() -> Option<String> {
    get().last_seen_version
}

pub fn set_last_seen_version(v: &str) {
    let v = clean_version(v);
    update(|s| s.last_seen_version = v);
}

/// The first-launch screen was shown (and answered).
pub fn first_launch_done() -> bool {
    get().first_launch_done
}

pub fn set_first_launch_done() {
    // (there is only one program from their first day on)
    update(|s| (s.first_launch_done, s.told_one) = (true, true));
}

/// Somebody has played here with a build from before there was only one, and nobody has told them.
pub fn knows_two() -> bool {
    let s = get();
    s.first_launch_done && !s.told_one
}

pub fn set_told_one() {
    update(|s| s.told_one = true);
}

/// A version string as stored: `0.2.44`, `1.0.0-rc.1`.
fn clean_version(v: &str) -> Option<String> {
    let v: String = v.trim().chars().filter(|c| c.is_ascii_alphanumeric() || ".-+".contains(*c)).take(32).collect();
    (!v.is_empty()).then_some(v)
}

/// The settings if they are loaded and free (crash handler: never waits).
pub fn try_get() -> Option<Settings> {
    CURRENT.try_lock().ok().and_then(|c| c.as_deref().cloned())
}

/// The name of whoever has none.
pub const NOBODY: &str = "Settler";

/// The local player's name in network games (`WUSEL_NAME`, else the
/// system's user name, else "Settler").
pub fn player_name() -> String {
    ["WUSEL_NAME", "USER", "USERNAME"]
        .iter()
        .filter_map(|k| std::env::var(k).ok())
        .map(|n| n.trim().chars().filter(|c| !c.is_control()).take(24).collect::<String>())
        .find(|n| !n.is_empty())
        .unwrap_or_else(|| NOBODY.into())
}

/// The preset that counts until the file of the settings names one. Whoever has such a file has played before: nobody
/// gets another balance by an update.
fn first_preset(known: bool) -> &'static str {
    if known { crate::options::DEFAULT } else { crate::options::FIRST }
}

/// The current settings (loaded on first use): the machine's, then the
/// current account's options over them.
pub fn get() -> Settings {
    Settings::clone(&now())
}

/// The same to look at only, without a copy of all of it: for what is asked many times for every picture.
pub fn now() -> Arc<Settings> {
    let mut cur = CURRENT.lock().unwrap();
    cur.get_or_insert_with(|| {
        let mut s = Settings { preset: first_preset(path().exists()).into(), ..Settings::default() };
        s.read(&crate::paths::text_of(&path()), |k| !is_account_key(k));
        s.read(&crate::paths::text_of(&account_path()), is_account_key);
        wusel_match::lends::join(s.join_copies);
        wusel_sound::device::choose(s.sound_output.as_ref().map(|o| o.id.clone()));
        Arc::new(s)
    })
    .clone()
}

/// The account changed: its options are read again on the next `get`.
pub fn reload() {
    let machine = CURRENT.lock().unwrap().take();
    if let Some(m) = machine {
        // keep this run's machine settings (they are on disk anyway)
        let mut s = Settings::default();
        s.read(&m.text("", |k| !is_account_key(k)), |_| true);
        s.read(&crate::paths::text_of(&account_path()), is_account_key);
        *CURRENT.lock().unwrap() = Some(Arc::new(s));
    }
}

/// What to write: `now`, but of what has not changed here since `before`, what is in the file. That
/// is where another running program with the same folder has written meanwhile. A key that this
/// version does not know stays, unless it is `foreign` to this file.
fn with_changes(file: &str, before: &str, now: &str, foreign: impl Fn(&str) -> bool) -> String {
    let lines = |text: &str| -> Vec<(String, String)> {
        let of = |l: &str| l.split_once('=').map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()));
        text.lines().map(str::trim).filter(|l| !l.starts_with(['#', ';'])).filter_map(of).collect()
    };
    let (file, before, now_lines) = (lines(file), lines(before), lines(now));
    let value = |all: &[(String, String)], key: &str| all.iter().rfind(|(k, _)| k == key).map(|(_, v)| v.clone());
    let mut out: String = now.lines().filter(|l| l.starts_with('#')).map(|l| format!("{l}\n")).collect();
    let mut done: Vec<&str> = Vec::new();
    for (key, _) in now_lines.iter().chain(&file) {
        if done.contains(&key.as_str()) || foreign(key) {
            continue;
        }
        done.push(key);
        let (old, new, there) = (value(&before, key), value(&now_lines, key), value(&file, key));
        // (a file that lacks it: it was never written, or by an older version)
        let kept = if old == new { there.or(new) } else { new };
        if let Some(v) = kept {
            out.push_str(&format!("{key} = {v}\n"));
        }
    }
    out
}

/// Change the settings and write them to disk (if anything changed).
pub fn update(f: impl FnOnce(&mut Settings)) {
    let mut s = get();
    let old = s.clone();
    f(&mut s);
    if s == old {
        return;
    }
    *CURRENT.lock().unwrap() = Some(Arc::new(s.clone()));
    crate::options::changed();
    let files = [
        (path(), "# Wusel Engine settings of this machine\n", false),
        (account_path(), "# Wusel Engine options of this player\n", true),
    ];
    for (p, head, account) in files {
        let keep = |k: &str| is_account_key(k) == account;
        let (new, before) = (s.text(head, keep), old.text(head, keep));
        if new == before && p.is_file() {
            continue;
        }
        let new = with_changes(&crate::paths::text_of(&p), &before, &new, |k| is_account_key(k) != account);
        if let Err(e) = wusel_files::replace(&p, new.as_bytes()) {
            log::warn!("writing {}: {e}", p.display());
        }
    }
}

/// What was changed in the settings of the setup goes into the file of the program it has installed.
pub fn hand_on(to: &Path, before: &str, now: &str) {
    let text = with_changes(&crate::paths::text_of(to), before, now, |_| false);
    if let Err(e) = wusel_files::replace(to, text.as_bytes()) {
        log::warn!("writing {}: {e}", to.display());
    }
}

/// Whether a line of the settings stays when everybody begins with new ones: only the language, and the folders in which there
/// is a game. Everything else goes, whatever comes later, too: nobody has to think of a new setting here.
fn stays_for_all(key: &str, value: &str) -> bool {
    use wusel_match::{GameId, files};
    let Some(tag) = key.strip_prefix("folder_") else { return key == "language" };
    let folder = home::read(Path::new(value));
    match crate::home::gather::game_of(tag) {
        Some(game) => game.is_in(&folder),
        // (another copy of any of them, which nobody uses now)
        None => GameId::ALL.into_iter().any(|g| g.is_in(&folder)) || files::is_tenth(&folder),
    }
}

/// The lines of these settings that stay then, and the preset a new installation has: a file without one is taken for that of
/// somebody who had played before there were any. (Which graphics work here the start finds out by itself, see `interface.rs`.)
pub fn kept_for_all(text: &str) -> String {
    let stays = |l: &&str| l.split_once('=').is_some_and(|(k, v)| stays_for_all(k.trim(), v.trim()));
    text.lines().filter(stays).map(|l| format!("{l}\n")).chain([format!("preset = {}\n", first_preset(false))]).collect()
}

/// These settings for a program elsewhere: the games lie in these folders now, by their tags, and
/// what was written as seen from this program is written out.
pub fn with_folders(text: &str, mut places: BTreeMap<&str, String>) -> String {
    let mut line = |l: &str| {
        let Some((key, v)) = l.split_once('=').map(|(k, v)| (k.trim(), v.trim())).filter(|(k, _)| *k == "last_map" || k.starts_with("folder_")) else { return l.to_owned() };
        let new = key.strip_prefix("folder_").and_then(|tag| places.remove(tag));
        let old = || home::read(Path::new(v)).to_str().unwrap_or(v).to_owned();
        format!("{key} = {}", new.unwrap_or_else(old))
    };
    let mut lines: Vec<String> = text.lines().map(&mut line).collect();
    lines.extend(places.into_iter().map(|(tag, place)| format!("folder_{tag} = {place}")));
    lines.into_iter().map(|l| l + "\n").collect()
}

/// At start, if everything is beside the program: folders that move with it are written as seen from
/// there. (They may come from the time before, or somebody has copied the files.)
pub fn move_along() {
    if !home::is_portable() {
        return;
    }
    let text = crate::paths::text_of(&path());
    let line = |l: &str| {
        let Some((k, v)) = l.split_once('=').filter(|(k, _)| k.trim() == "last_map" || k.starts_with("folder_")) else { return l.to_owned() };
        let place = home::written(&home::read(Path::new(v.trim())));
        place.to_str().map_or(l.to_owned(), |p| format!("{k}= {p}"))
    };
    let new: String = text.lines().map(|l| line(l) + "\n").collect();
    if new != text
        && let Err(e) = wusel_files::replace(&path(), new.as_bytes())
    {
        log::warn!("writing {}: {e}", path().display());
    }
}

/// Text language: `WUSEL_LANG` overrides the setting (tests, screenshots).
pub fn language() -> wusel_formats::text::Language {
    let n = std::env::var("WUSEL_LANG")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| get().language);
    wusel_formats::text::Language(n)
}

/// The game's texts in the current language, with the symbolic names read
/// from the user's executable.
pub fn load_texts(game_dir: &std::path::Path) -> (Option<wusel_formats::text::Texts>, Vec<String>) {
    wusel_match::lends::texts(game_dir, language())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without one, a path is not a whole one on Windows.
    const DISK: &str = if cfg!(windows) { "C:" } else { "" };

    /// Two running programs with the same folder, and an older version's file.
    #[test]
    fn only_what_was_changed_here_is_written() {
        let of = |text: &str| Settings::parse(text).text("# head\n", |k| !is_account_key(k));
        let started = of("language = 1\nfx_volume = 30\npreset = mine\n");
        // the other one has chosen another preset and a folder, and is of a later version
        let file = of("language = 1\nfx_volume = 30\npreset = theirs\nfolder_s3 = @/games/III\n".replace('@', DISK).as_str()) + "later = 7\nscroll_speed = 9\n";
        let mut here = Settings::parse(&started);
        (here.language, here.fx) = (2, None);
        let new = with_changes(&file, &started, &here.text("# head\n", |k| !is_account_key(k)), is_account_key);
        let read = Settings::parse(&new);
        assert_eq!((read.language, read.fx, read.preset.as_str()), (2, None, "theirs"));
        assert_eq!(read.folders["s3"], PathBuf::from(format!("{DISK}/games/III")));
        assert!(new.starts_with("# head\n") && new.contains("\nlater = 7\n") && !new.contains("scroll_speed"), "{new}");
        // nothing there yet
        assert_eq!(with_changes("", &started, &started, is_account_key), started);
    }

    /// What a crash finds in the file before anybody has read it.
    #[test]
    fn crash_reports_before_the_settings_are_read() {
        assert_eq!([first_preset(true), first_preset(false)], ["recommended", "ubo"], "only a new installation begins with another balance");
        assert!(!has_begun_in("language = 2\n") && has_begun_in("language = 2\nfirst_launch_done = 1\n"));
        assert!(crash_reports_in("") && crash_reports_in("language = 2
crash_reports = 1
"));
        assert!(!crash_reports_in("language = 2
crash_reports = 0
"));
    }

    #[test]
    fn roundtrip() {
        let s = Settings {
            language: 2,
            fx: Some(40),
            music: None,
            work: Some(70),
            user_mp3: Some(true),
            sound_output: Some(wusel_sound::device::Output { id: "wasapi:{0.0.0}.{a=b}".into(), name: "Headphones (USB)".into() }),
            graphics: "gl".into(),
            drawing: 2,
            graphics_failed: vec!["first".into(), "vulkan".into()],
            border_scroll: true,
            scroll_speed: 70,
            msg_mask: 0x300_0003,
            message_finds: 0x25,
            difficulty: 1,
            show_videos: false,
            intro_seen: true,
            fullscreen: Some(true),
            crash_reports: false,
            match_days: Some(0),
            match_room: 20,
            offer_warpzone: false,
            online_service: false,
            join_copies: false,
            preset: "my-game".into(),
            controller: false,
            auto_updates: Updates::Ask,
            test_versions: true,
            show_changelog: false,
            last_seen_version: Some("0.2.44".into()),
            first_launch_done: true,
            told_one: true,
            campaign_preset: 0,
            last_map: Some(PathBuf::from(format!("{DISK}/maps/two words = one.swd"))),
            last_tribe: Some("s4-1".into()),
            statistics_spot: Some((0.25, 1.0)),
            statistics_large: true,
            statistics_small: true,
            statistics_small_spot: Some((1.0, 0.5)),
            map_marks: Some(2),
            message_bar: 2,
            chat_spot: Some((0.5, 0.25)),
            chat_size: Some((0.75, 0.5)),
            panel_below: "21,view,-numbers".into(),
            original: Some("s3".into()),
            guests: true,
            experimental: true,
            widelands: Some(true),
            folders: [("s2".to_string(), PathBuf::from(format!("{DISK}/games/The Settlers II")))].into(),
            counters: [("s3".to_string(), "carriers,coal".to_string()), ("s4".to_string(), String::new())].into(),
            menu_size: 3,
            screen: 2,
            keep_pointer: true,
            colour_filter: 2,
            show_free: true,
            own: [("menu".to_string(), "oak".to_string()), ("vanilla_menu".to_string(), "original".to_string())].into(),
        };
        assert_eq!(Settings::parse(&s.to_text()), s);
        // the machine's file keeps the preset and the global switches
        let machine = Settings::parse(&s.text("", |k| !is_account_key(k)));
        assert_eq!((machine.preset.as_str(), machine.auto_updates, machine.test_versions, machine.first_launch_done), ("my-game", Updates::Ask, true, true));
        assert_eq!(machine.last_seen_version.as_deref(), Some("0.2.44"));
        let d = Settings::parse("preset = ../x y\nlast_seen_version = \nfirst_launch_done = 1\n");
        assert_eq!(d.preset, "xy");
        assert_eq!(d.last_seen_version, None);
        assert!(d.first_launch_done && d.show_changelog && d.controller);
        // (what "on" and "off" were in older versions stays that)
        let updates = |v: &str| Settings::parse(&format!("auto_updates = {v}\n")).auto_updates;
        assert_eq!(["0", "1", "2", "3", "7", "x"].map(updates), [Updates::Off, Updates::Before, Updates::Beside, Updates::Ask, Updates::Before, Updates::Before]);
        assert_eq!(Settings::parse("garbage\nlanguage = 99\nscroll_speed=x\n").language, 18);
        // (nothing of the player's goes because of a word that nobody understands)
        let matches = |text: &str| Settings::parse(text).match_days;
        assert_eq!(["", "match_days = 8", "match_days = x", "match_days = 0", "match_days = 90"].map(matches), [None, None, None, Some(0), Some(90)]);
        // (the ground of Settlers IV was chosen in two places)
        let ground = |text: &str| ["hd_ground", "ground_set", "vanilla_ground_set"].map(|key| Settings::parse(text).own.get(key).cloned().unwrap_or_default());
        assert_eq!(ground("own_hd_ground = snow\n"), ["1", "snow", "snow"]);
        assert_eq!(ground("own_hd_ground = lava\n"), ["1", "new-world", "new-world"]);
        assert_eq!(ground("own_hd_ground = off\n"), ["0", "", ""]);
        assert_eq!(ground("own_ground_set = first\nown_hd_ground = map\n"), ["1", "first", ""]);
        assert_eq!(ground("own_ground_set = first\nown_hd_ground = 0\n"), ["0", "first", ""], "as it is written now");
        // (there is one main menu: what somebody had chosen of the former ones is kept, and counts nowhere)
        let former = ["menu = original", "menu = living", "menu = storybook", "menu = toybox", "menu = village", "menu = oak", "menu = stone", "front_page = plain", "front_page = village"];
        let former = former.into_iter().chain(["menus_tidy = 0", "menus_tidy = 1", "menus_drawn = 0", "menus_drawn = 1", "menu_hour = day", "menu_hour = clock", "menu_hour = evening"]);
        for (was, vanilla) in former.flat_map(|was| [(was, ""), (was, "vanilla_")]) {
            let old = Settings::parse(&format!("fx_volume = 7\nown_{vanilla}{was}\nmusic_volume = 8\n"));
            let key = was.split(' ').next().unwrap();
            assert!(wusel_options::find(key).is_none() && old.own.len() == 1, "{was}");
            assert_eq!(Settings { own: Default::default(), ..old }, Settings::parse("fx_volume = 7\nmusic_volume = 8\n"), "{was}");
        }
        // the size of the menus is a word, and an unknown one changes nothing
        assert_eq!(["small", "huge", "large"].map(|w| Settings::parse(&format!("menu_size = {w}\n")).menu_size), [0, 1, 2]);
    }
}
