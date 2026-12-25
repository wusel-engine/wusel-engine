//! Single-player front end: campaign selection per tribe and per add-on,
//! mission lists with the player's progress, briefings, tutorials, free
//! maps with a game set-up, the load-game list, the options screen and the
//! end-of-game screen. The screens are the original containers of
//! `GUISetStartscreens.DAT` and the add-on start-screen DATs; what their
//! controls do is decided here (the original's dialog code is not
//! specified).

use crate::campaign::{self, Campaign, Pack, Progress};
use crate::end_table::{Click, Look, Table, Tip};
use crate::painter::{MCtl, Painter, hit, inside};
use crate::sprite::SpriteRef;
use wusel_formats::guidat::{Container, Control, GuiDat};
use wusel_formats::map::MapFile;
use wusel_game::script::Slot;
use wusel_match::{Changes, GameId};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A start-screen DAT and its GUI gfx set.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dat {
    Start,
    AddOn,
    MissionCd,
    NewWorld,
    Great,
}

impl Dat {
    fn file(self) -> &'static str {
        match self {
            Dat::Start => "GUISetStartscreens.DAT",
            Dat::AddOn => "GUISetAOStartscreens.DAT",
            Dat::MissionCd => "GUISetMDStartscreens.DAT",
            Dat::NewWorld => "GUISetMD2Startscreens.DAT",
            Dat::Great => "GUISetXMD3Startscreens.DAT",
        }
    }
    pub fn set(self) -> u32 {
        match self {
            Dat::Start => 0,
            Dat::AddOn => 28,
            Dat::MissionCd => 18,
            Dat::NewWorld | Dat::Great => 40,
        }
    }
}

/// A game to start from the menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub map: PathBuf,
    /// Campaign difficulty (0 easy, 1 normal/hard).
    pub difficulty: u8,
    /// Free game: player slots (None = the map's own set-up).
    pub slots: Option<Vec<Slot>>,
    pub tribes: Vec<u8>,
    pub start_resources: Option<u8>,
    /// Free game mode (1 conflict, 2 cooperation, 3 economy, 5 free settle).
    pub mode: Option<u8>,
    /// Local split screen: the players of the further views (empty: one
    /// view; player 1 again: one tribe together).
    pub views: Vec<u8>,
    /// Changed numbers of buildings and units (never for campaign missions).
    pub changes: Changes,
}

/// The tribes of a quick match: the game's own, and with "More tribes" those of other games.
pub fn quick_tribes() -> Vec<u8> {
    let more = crate::options::on("more_tribes");
    GameId::S4.all_tribes().filter(|t| more || GameId::S4.tribes().contains(t)).collect()
}

/// A map for a quick free game (`SpMenu::quick_maps`).
#[derive(Clone, Debug)]
pub struct QuickMap {
    pub path: PathBuf,
    pub name: String,
    pub players: usize,
    /// Free game modes it allows (1 conflict, 2 cooperation, 3 economy, 5 free settle).
    pub modes: Vec<u8>,
    /// The map's own start resources 1..3.
    pub resources: u8,
    /// Slot 1's tribe when the map sets it (else the player picks one).
    pub fixed_tribe: Option<u8>,
}

/// How a finished game ended (for the end-of-game screen).
#[derive(Clone, Debug)]
pub struct GameResult {
    pub won: bool,
    /// Campaign map stem or tutorial number that was played.
    pub campaign: Option<(&'static str, usize)>,
    pub tutorial: bool,
    pub title: String,
    /// The numbers of all players.
    pub table: Option<Table>,
    /// The scripts' own win/lose text name, if they gave one.
    pub message: Option<String>,
}

pub enum SpAction {
    /// Back to the main menu.
    Main,
    Launch(Launch),
    Load(PathBuf),
    /// A savegame in the player's online account (its blob name).
    Download(String),
    /// Play a video (table index) over the menu.
    Video(usize),
    /// Open the engine settings (settings_ui.rs).
    EngineSettings,
}

/// Single-player screens.
#[derive(Clone, PartialEq, Debug)]
pub enum Sp {
    /// Container 7: campaign kind, free maps, difficulty.
    LocalType,
    /// Container 8: the three races' missions.
    ThreeRaces,
    /// Container 9: the Dark Tribe campaign.
    Dark,
    /// Container 11: tutorials.
    Tutorials,
    /// Add-on hub or campaign list: (DAT, container).
    Pack(Dat, usize),
    Briefing {
        campaign: &'static str,
        mission: usize,
    },
    /// Container 6.
    Load,
    /// Container 3: free maps with the game set-up.
    FreeMaps,
    /// Game settings of a free game (start container 19).
    GameSettings,
    /// Briefing of a free map before the game (start container 10).
    FreeBriefing,
    /// Settings (language, volumes, tooltips, autosave).
    Options,
    /// Container 12: end of a game.
    Result,
    /// Containers 13 and 21: the numbers of all players after a game.
    Table,
    /// Random-map parameters (Mission CD DAT container 7).
    RandomMap,
}

/// Control ids of a briefing container.
struct BriefIds {
    dat: Dat,
    container: usize,
    heading: u16,
    back: u16,
    ok: u16,
    story: u16,
    tips: u16,
    title: u16,
    briefing: u16,
    up: u16,
    down: u16,
    caption: u16,
    toggle: u16,
    preview: u16,
    /// The pre-rendered mission picture.
    picture: u16,
}

fn brief_ids(pack: Pack) -> BriefIds {
    let b = |dat, container, ids: [u16; 12]| BriefIds {
        dat,
        container,
        heading: ids[0],
        back: ids[1],
        ok: ids[2],
        story: ids[3],
        tips: ids[4],
        title: ids[5],
        briefing: ids[6],
        up: ids[7],
        down: ids[8],
        caption: ids[9],
        toggle: ids[10],
        preview: ids[11],
        picture: if dat == Dat::AddOn { 6 } else { ids[11] - 1 },
    };
    match pack {
        Pack::Base => b(
            Dat::Start,
            10,
            [
                2054, 2055, 2056, 2057, 2058, 2068, 2069, 2070, 2071, 2072, 2073, 2075,
            ],
        ),
        Pack::AddOn => b(Dat::AddOn, 7, [13, 1, 2, 14, 19, 22, 15, 21, 5, 3, 20, 4]),
        Pack::MissionCd => b(
            Dat::MissionCd,
            5,
            [
                1866, 1867, 1868, 1869, 1870, 1871, 1872, 1873, 1874, 1875, 1876, 1878,
            ],
        ),
        Pack::NewWorld => b(
            Dat::NewWorld,
            1,
            [
                1802, 1803, 1804, 1805, 1806, 1807, 1808, 1809, 1810, 1811, 1812, 1814,
            ],
        ),
        Pack::Great => b(
            Dat::Great,
            1,
            [
                2914, 2915, 2916, 2917, 2918, 2919, 2920, 2921, 2922, 2923, 2924, 2926,
            ],
        ),
    }
}

/// Mission buttons: (DAT, container) → [(control id, campaign, mission)].
fn mission_buttons(dat: Dat, container: usize) -> Vec<(u16, &'static str, usize)> {
    let run = |first: u16, camp: &'static str, n: usize| {
        (0..n)
            .map(move |i| (first + i as u16, camp, i))
            .collect::<Vec<_>>()
    };
    match (dat, container) {
        (Dat::Start, 8) => [
            run(2044, "roman", 3),
            run(2038, "viking", 3),
            run(2041, "maya", 3),
        ]
        .concat(),
        (Dat::Start, 9) => run(2081, "dark", 12),
        (Dat::AddOn, 1) => run(47, "ao_roman", 4),
        (Dat::AddOn, 2) => run(112, "ao_viking", 4),
        (Dat::AddOn, 3) => run(34, "ao_maya", 4),
        (Dat::AddOn, 4) => run(77, "ao_settle", 4),
        (Dat::AddOn, 5) => run(91, "ao_trojan", 12),
        (Dat::MissionCd, 0) => run(1917, "md_bonus", 1),
        (Dat::MissionCd, 1) => run(1903, "md_dark", 5),
        (Dat::MissionCd, 2) => run(1889, "md_historical", 5),
        (Dat::MissionCd, 3) => run(1950, "md_conquer", 5),
        (Dat::MissionCd, 4) => [run(1941, "md_eco", 3), run(1944, "md_conflict", 3)].concat(),
        (Dat::NewWorld, 0) => [
            run(1827, "md2_roman", 5),
            run(1832, "md2_viking", 5),
            run(1837, "md2_trojan", 5),
            run(1842, "md2_maya", 5),
        ]
        .concat(),
        (Dat::Great, 0) => [
            run(2939, "xmd3_roman", 4),
            run(2943, "xmd3_viking", 4),
            run(2947, "xmd3_trojan", 4),
            run(2951, "xmd3_maya", 4),
        ]
        .concat(),
        _ => Vec::new(),
    }
}

/// A mission button's caption: a short ordinal label ("1st Roman mission",
/// "Vikings 2", "Mission 7"); the mission title is the button's tooltip.
/// `None`: the screen is not covered there (titles stay).
enum Caption {
    Name(String),
    Id(u16),
}

fn mission_caption(campaign: &str, i: usize) -> Option<Caption> {
    let n = |pre: &str| Some(Caption::Name(format!("{pre}_{}", i + 1)));
    match campaign {
        "viking" => [2103u16, 2104, 2105].get(i).map(|&t| Caption::Id(t)),
        "maya" => [2036u16, 2037, 2038].get(i).map(|&t| Caption::Id(t)),
        "roman" => [2065u16, 2066, 2067].get(i).map(|&t| Caption::Id(t)),
        "dark" => [792u16, 793, 796, 797, 798, 799, 3739, 3740, 3741, 3742, 3743, 3744]
            .get(i)
            .map(|&t| Caption::Id(t)),
        "ao_roman" => n("AO_B_CAPTION_ROMAN"),
        "ao_viking" => n("AO_B_CAPTION_VIKING"),
        "ao_maya" => n("AO_B_CAPTION_MAYAN"),
        "ao_settle" => n("AO_B_CAPTION_SETTLE"),
        "ao_trojan" => Some(Caption::Name(format!("AO_B_CAPTION_TROJAN_{:02}", i + 1))),
        "md_dark" => n("MD_B_CAPTION_DARK"),
        "md_historical" => n("MD_B_CAPTION_HISTORICAL"),
        "md_conquer" => n("MD_B_CAPTION_CONQUER"),
        "md_eco" => n("MD_B_CAPTION_ECO"),
        "md_conflict" => n("MD_B_CAPTION_CONFLICT"),
        _ => None,
    }
}

/// The pre-rendered mission picture of a campaign briefing, shown with the
/// tips: the first image of the campaign in the screen's set.
fn mission_picture(campaign: &str) -> Option<u16> {
    Some(match campaign {
        "roman" => 257,
        "viking" => 263,
        "maya" => 260,
        "dark" => 266,
        "ao_roman" => 106,
        "ao_viking" => 114,
        "ao_maya" => 102,
        "ao_settle" => 110,
        "ao_trojan" => 118,
        "md_dark" => 116,
        "md_conquer" => 124,
        "md_historical" => 111,
        "md_eco" => 121,
        "md_conflict" => 108,
        "md_bonus" => 107,
        _ => return None,
    })
}

/// Navigation buttons: (DAT, container, control) → screen.
fn nav(dat: Dat, container: usize, id: u16) -> Option<Option<Sp>> {
    use Dat::*;
    let to = |s: Sp| Some(Some(s));
    match (dat, container, id) {
        (Start, 7, 2401) => to(Sp::ThreeRaces),
        (Start, 7, 2400) => to(Sp::Dark),
        (Start, 7, 2404) => to(Sp::FreeMaps),
        (Start, 7, 2403) | (Start, 11, 2797) | (Start, 6, 2339) => Some(None),
        (Start, 8, 2037) | (Start, 9, 2080) => to(Sp::LocalType),
        (AddOn, 0, 59) | (MissionCd, 0, 1925) | (NewWorld, 0, 1826) | (Great, 0, 2938) => {
            Some(None)
        }
        (AddOn, 0, 60) => to(Sp::Pack(AddOn, 1)),
        (AddOn, 0, 61) => to(Sp::Pack(AddOn, 2)),
        (AddOn, 0, 62) => to(Sp::Pack(AddOn, 3)),
        (AddOn, 0, 63) => to(Sp::Pack(AddOn, 4)),
        (AddOn, 0, 66) => to(Sp::Pack(AddOn, 5)),
        (AddOn, 1, 46) | (AddOn, 2, 111) | (AddOn, 3, 33) | (AddOn, 4, 81) | (AddOn, 5, 90) => {
            to(Sp::Pack(AddOn, 0))
        }
        (MissionCd, 0, 1918) => to(Sp::Pack(MissionCd, 1)),
        (MissionCd, 0, 1920) => to(Sp::Pack(MissionCd, 2)),
        (MissionCd, 0, 1916) => to(Sp::Pack(MissionCd, 3)),
        (MissionCd, 0, 1919) => to(Sp::Pack(MissionCd, 4)),
        (MissionCd, 1, 1915)
        | (MissionCd, 2, 1901)
        | (MissionCd, 3, 1949)
        | (MissionCd, 4, 1940) => to(Sp::Pack(MissionCd, 0)),
        _ => None,
    }
}

/// Difficulty radio buttons (easy, normal) of a hub.
fn difficulty_radios(dat: Dat, container: usize) -> Option<(u16, u16)> {
    match (dat, container) {
        (Dat::Start, 7) => Some((2413, 2414)),
        (Dat::AddOn, 0) => Some((64, 65)),
        (Dat::MissionCd, 0) => Some((1923, 1924)),
        (Dat::NewWorld, 0) => Some((1824, 1825)),
        (Dat::Great, 0) => Some((2936, 2937)),
        _ => None,
    }
}

/// Heading label of a screen and its text name.
fn heading(dat: Dat, container: usize) -> Option<(u16, &'static str)> {
    Some(match (dat, container) {
        (Dat::Start, 7) => (2402, "GUI_S4S_SP_TT"),
        (Dat::Start, 8) => (2036, "GUI_S_THREER_TT"),
        (Dat::Start, 9) => (2079, "GUI_S_DARTRI_TT"),
        (Dat::Start, 11) => (2796, "GUI_CAPTION_MENU_TUTORIAL"),
        (Dat::Start, 6) => (2338, "GUI_CAPTION_MENU_LOAD"),
        (Dat::Start, 3) => (2474, "GUI_S_LT_SINGPL_TT"),
        (Dat::AddOn, 0) => (74, "AO_CAPTION_MENU"),
        (Dat::AddOn, 1) => (58, "AO_CAPTION_ROMAN_MENU"),
        (Dat::AddOn, 2) => (123, "AO_CAPTION_VIKING_MENU"),
        (Dat::AddOn, 3) => (45, "AO_CAPTION_MAYAN_MENU"),
        (Dat::AddOn, 4) => (89, "AO_CAPTION_SETTLE_MENU"),
        (Dat::AddOn, 5) => (110, "AO_CAPTION_TROJAN_MENU"),
        (Dat::MissionCd, 0) => (1921, "MD_CAPTION_MENU"),
        (Dat::MissionCd, 1) => (1902, "MD_CAPTION_DARK_MENU"),
        (Dat::MissionCd, 2) => (1888, "MD_CAPTION_HISTORICAL_MENU"),
        (Dat::MissionCd, 3) => (1948, "MD_CAPTION_CONQUER_MENU"),
        (Dat::MissionCd, 4) => (1947, "MD_CAPTION_ECOCONFLICT_MENU"),
        _ => return None,
    })
}

/// The screen listing a campaign's missions.
fn list_screen(c: &Campaign) -> Sp {
    match c.id {
        "roman" | "viking" | "maya" => Sp::ThreeRaces,
        "dark" => Sp::Dark,
        "md_bonus" => Sp::Pack(Dat::MissionCd, 0),
        "md_dark" => Sp::Pack(Dat::MissionCd, 1),
        "md_historical" => Sp::Pack(Dat::MissionCd, 2),
        "md_conquer" => Sp::Pack(Dat::MissionCd, 3),
        "md_eco" | "md_conflict" => Sp::Pack(Dat::MissionCd, 4),
        "ao_roman" => Sp::Pack(Dat::AddOn, 1),
        "ao_viking" => Sp::Pack(Dat::AddOn, 2),
        "ao_maya" => Sp::Pack(Dat::AddOn, 3),
        "ao_settle" => Sp::Pack(Dat::AddOn, 4),
        "ao_trojan" => Sp::Pack(Dat::AddOn, 5),
        id if id.starts_with("md2_") => Sp::Pack(Dat::NewWorld, 0),
        _ => Sp::Pack(Dat::Great, 0),
    }
}

/// What the free-map list knows about a map.
#[derive(Clone, Default)]
pub struct MapInfo {
    pub size: u32,
    pub tribes: Vec<u8>,
    #[allow(dead_code)]
    pub title: String,
    pub goal: String,
    pub resources: u8,
    /// Team setups (chunk 3): name, team per player.
    pub setups: Vec<(String, Vec<u8>)>,
    /// 256×256 preview, RGBA.
    pub preview: Option<Vec<u8>>,
    /// Map format version (40 = add-on map).
    pub version: u32,
    /// General info: game type and map flags.
    pub game_type: u32,
    pub flags: u16,
    /// Neither chunk 7 nor 8 ("empty map").
    pub empty: bool,
    /// Slot control per setup (0 open, 1 human, 2 computer).
    pub controls: Vec<Vec<u8>>,
    /// Player names from the map (often empty) and start positions.
    pub names: Vec<String>,
    pub starts: Vec<(u32, u32)>,
}

impl MapInfo {
    fn u0(&self) -> bool {
        self.flags & 0x001 != 0 && self.empty
    }
    fn u1(&self) -> bool {
        self.flags & 0x002 != 0
    }
    fn u2(&self) -> bool {
        self.flags & 0x004 == 0 && self.empty
    }
    /// Teams of setup 0: highest team + 1.
    fn team_count(&self) -> usize {
        self.setups
            .first()
            .and_then(|s| s.1.iter().max().map(|&t| t as usize + 1))
            .unwrap_or(self.tribes.len())
            .max(1)
    }
    /// Possible modes: conflict, cooperation, economy, free settle.
    fn modes(&self) -> [bool; 4] {
        let one = self.team_count() <= 1;
        let coop = self.game_type & 2 != 0;
        [
            !one && !coop,
            coop,
            self.flags & 0x010 != 0 && !one,
            one || (self.u1() && self.u2()),
        ]
    }
    fn initial_mode(&self) -> u8 {
        let m = self.modes();
        if self.game_type & 2 != 0 {
            2
        } else if m[3] && !m[0] && !m[2] {
            if self.flags & 0x080 != 0 { 1 } else { 5 }
        } else {
            1
        }
    }
    /// A solo map for the local list (rule 5).
    fn solo(&self) -> bool {
        self.tribes.len() == 1
            || (self.u1() && self.u2())
            || !self
                .controls
                .first()
                .is_some_and(|c| c.iter().skip(1).any(|&k| k == 1))
    }
}

/// Description chunk text: title@subtitle@body, `$NAME$` → global text.
/// Briefing texts of a map: title, subtitle, body, tips.
pub fn map_briefing(
    m: &MapFile,
    texts: Option<&wusel_formats::text::Texts>,
    german: bool,
) -> [String; 4] {
    let read = |k: u32| -> String {
        m.chunk(k)
            .and_then(|c| m.unpack(c).ok())
            .map(|d| {
                let end = d.iter().position(|&b| b == 0).unwrap_or(d.len());
                let (s, _, _) = encoding_rs::WINDOWS_1252.decode(&d[..end]);
                s.trim().replace("\r\n", "\n")
            })
            .unwrap_or_default()
    };
    let c11 = read(11);
    let (mut desc, mut tips) = if german { (c11.clone(), read(12)) } else { (read(14), read(15)) };
    if let Some(name) = c11.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        let valid = !name.is_empty()
            && name.len() <= 125
            && name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if valid {
            let base = name.strip_suffix("_DESC").unwrap_or(name);
            if let Some(t) = texts.and_then(|t| t.by_name(&format!("{base}_DESC"))) {
                desc = t.to_string();
            }
            if let Some(t) = texts.and_then(|t| t.by_name(&format!("{base}_TIPS"))) {
                tips = t.to_string();
            }
        }
    }
    let mut parts = desc.splitn(3, '@');
    let (a, b, c) = (parts.next(), parts.next(), parts.next());
    match (a, b, c) {
        (Some(t), Some(sub), Some(body)) => [t.trim().into(), sub.trim().into(), body.trim().into(), tips],
        (Some(t), Some(body), None) => [t.trim().into(), String::new(), body.trim().into(), tips],
        (Some(body), None, _) => [String::new(), String::new(), body.trim().into(), tips],
        _ => [String::new(), String::new(), String::new(), tips],
    }
}

pub fn map_description(
    m: &MapFile,
    texts: Option<&wusel_formats::text::Texts>,
    german: bool,
) -> (String, String) {
    let read = |k: u32| -> String {
        m.chunk(k)
            .and_then(|c| m.unpack(c).ok())
            .map(|d| {
                let end = d.iter().position(|&b| b == 0).unwrap_or(d.len());
                let (s, _, _) = encoding_rs::WINDOWS_1252.decode(&d[..end]);
                s.trim().to_string()
            })
            .unwrap_or_default()
    };
    let c11 = read(11);
    let mut text = if german { c11.clone() } else { read(14) };
    if let Some(name) = c11.strip_prefix('$').and_then(|s| s.strip_suffix('$')) {
        let valid = !name.is_empty()
            && name.len() <= 125
            && name
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if valid {
            let base = name.strip_suffix("_DESC").unwrap_or(name);
            if let Some(t) = texts.and_then(|t| t.by_name(&format!("{base}_DESC"))) {
                text = t.to_string();
            }
        }
    }
    let mut parts = text.splitn(3, '@');
    let title = parts.next().unwrap_or("").trim().to_string();
    let sub = parts.next().unwrap_or("").trim().to_string();
    if sub.is_empty() && !text.contains('@') {
        return (String::new(), title);
    }
    (title, sub)
}

fn read_map_info(path: &Path, texts: Option<&wusel_formats::text::Texts>, german: bool) -> MapInfo {
    let Ok(m) = wusel_match::setup::random::settlers_iv(path) else {
        return MapInfo::default();
    };
    let g = m.general().ok();
    let tribes: Vec<u8> = m
        .players()
        .unwrap_or_default()
        .iter()
        .map(|p| p.tribe.min(255) as u8)
        .collect();
    let mut setups = Vec::new();
    let mut controls = Vec::new();
    for sub in 0..10u16 {
        let Some(c) = m.chunks.iter().find(|c| c.kind == 3 && c.subtype == sub) else {
            continue;
        };
        let Ok(d) = m.unpack(c) else { continue };
        let name: String = d[..d.len().min(33)]
            .split(|&b| b == 0)
            .next()
            .unwrap_or(&[])
            .iter()
            .map(|&b| b as char)
            .collect();
        let teams = (0..tribes.len())
            .map(|i| d.get(0x21 + 2 * i).copied().unwrap_or(i as u8))
            .map(|t| if t > 8 { 0 } else { t })
            .collect();
        let ctl: Vec<u8> = (0..tribes.len())
            .map(|i| d.get(0x22 + 2 * i).copied().unwrap_or(2))
            .collect();
        controls.push(ctl);
        setups.push((name.trim().to_string(), teams));
    }
    let preview = m.chunk(4).and_then(|c| m.unpack(c).ok()).and_then(|d| {
        (d.len() >= 256 * 256 * 2).then(|| {
            d.chunks_exact(2)
                .take(256 * 256)
                .flat_map(|p| {
                    let v = u16::from_le_bytes([p[0], p[1]]);
                    // the original's 16-bit conversion keeps only the low
                    // four bits of each channel
                    let r = ((v >> 10) & 0xF) as u32 * 255 / 31;
                    let g = (((v >> 5) & 0xF) << 1) as u32 * 255 / 63;
                    let b = (v & 0xF) as u32 * 255 / 31;
                    [r as u8, g as u8, b as u8, 255]
                })
                .collect()
        })
    });
    let (title, goal) = map_description(&m, texts, german);
    let players = m.players().unwrap_or_default();
    let names = players.iter().map(|p| p.name.clone()).collect();
    let starts = players.iter().map(|p| p.start).collect();
    let empty = !m.chunks.iter().any(|c| c.kind == 7 || c.kind == 8);
    MapInfo {
        version: m.version,
        game_type: g.as_ref().map_or(0, |g| g.game_type),
        flags: g.as_ref().map_or(0, |g| g.flags),
        empty,
        controls,
        names,
        starts,
        size: g.as_ref().map_or(0, |g| g.size),
        resources: g
            .as_ref()
            .map_or(2, |g| g.start_resources.clamp(1, 3) as u8),
        tribes,
        title,
        goal,
        setups,
        preview,
    }
}

/// A savegame in the user's save directory.
#[derive(Clone, Debug)]
pub struct SaveEntry {
    /// In the player's online account, not on this machine: its blob name.
    pub cloud: Option<String>,
    pub path: PathBuf,
    pub name: String,
    pub date: String,
    pub modified: std::time::SystemTime,
}

impl SaveEntry {
    fn action(&self) -> SpAction {
        match &self.cloud {
            Some(name) => SpAction::Download(name.clone()),
            None => SpAction::Load(self.path.clone()),
        }
    }
}

/// Savegames, newest first.
pub fn list_saves() -> Vec<SaveEntry> {
    let Ok(rd) = std::fs::read_dir(crate::paths::saves_dir()) else {
        return Vec::new();
    };
    let mut v: Vec<SaveEntry> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "s4save"))
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            SaveEntry {
                cloud: None,
                name: crate::savegame::display_name(&path),
                date: format_time(modified),
                path,
                modified,
            }
        })
        .collect();
    v.sort_by(|a, b| b.modified.cmp(&a.modified));
    v
}

/// "YYYY-MM-DD HH:MM", as the clock of the player shows it.
pub fn format_time(t: std::time::SystemTime) -> String {
    crate::dates::moment(t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64)
}

/// Race icon of the game settings screen.
pub fn race_image(r: u8) -> u16 {
    match wusel_game::folk::kin(r) {
        0 => 33,
        1 => 34,
        2 => 32,
        3 => 35,
        4 => 38,
        _ => 332,
    }
}

/// `Config/AINames.cfg` Player1..8 (index 0 = slot 1).
fn load_ai_names(game_dir: &Path) -> Vec<String> {
    let path = wusel_formats::install::resolve(&game_dir.join("Config").join("AINames.cfg"));
    let text = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    (1..=8)
        .map(|i| {
            let key = format!("Player{i}");
            text.lines()
                .map(str::trim)
                .find(|l| l.split('=').next().map(str::trim) == Some(key.as_str()))
                .and_then(|l| l.split_once('='))
                .map(|(_, v)| v.trim().trim_matches('"').to_string())
                .unwrap_or_else(|| tr!("sp-ai-player"))
        })
        .collect()
}

/// Free-map screen state.
struct Free {
    /// 0 single player, 1 multiplayer, 2 user maps.
    cat: u8,
    list: Vec<PathBuf>,
    scroll: usize,
    sel: Option<usize>,
    info: HashMap<PathBuf, MapInfo>,
    /// Map settings: players, teams (alliance count), setup index,
    /// start resources, mode, game name.
    players: usize,
    teams: usize,
    setup: usize,
    resources: u8,
    mode: u8,
    name: String,
    /// Sort key 0..5 and direction (true = ascending).
    sort: u8,
    asc: bool,
    /// Game settings: the slots and the selected row.
    slots: Vec<GsSlot>,
    row: usize,
    /// Local split screen: views (1 = none) and whether its players share
    /// player 1's tribe (else each plays the next seat).
    split: u8,
    split_shared: bool,
    /// Typing a map's name (`map_search` option).
    search: crate::mapsearch::Search,
}

/// Random-map screen state.
struct Rnd {
    p: wusel_game::randmap::Params,
    /// The key as shown or typed; OK is off while it is not valid.
    key: String,
    key_ok: bool,
    seed_text: String,
    /// The edit field that has the keyboard (1972 seed, 1983 key).
    edit: Option<u16>,
    mode: u8,
    teams: u32,
    resources: u8,
    /// "Make preview" was pressed for these parameters.
    preview: Option<PathBuf>,
}

impl Rnd {
    fn new() -> Rnd {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| (d.as_nanos() % 1_000_000) as u32);
        let p = wusel_game::randmap::Params { seed, ..Default::default() };
        Rnd {
            key: p.key(),
            key_ok: true,
            seed_text: seed.to_string(),
            edit: None,
            p,
            mode: 1,
            teams: 2,
            resources: 2,
            preview: None,
        }
    }

    /// A parameter changed: the key follows it.
    fn changed(&mut self) {
        self.key = self.p.key();
        self.key_ok = true;
        self.preview = None;
        self.seed_text = self.p.seed.to_string();
        self.teams = self.teams.min(self.p.players).max(1);
    }
}

/// A player slot of the game settings screen.
#[derive(Clone)]
struct GsSlot {
    /// 0 Roman … 4 Trojan, 5 random.
    race: u8,
    race_free: bool,
    team: u8,
    colour: u8,
    /// 1 human, 2 computer easy, 3 computer normal.
    kind: u8,
    name: String,
}

pub struct SpMenu {
    game_dir: PathBuf,
    dats: HashMap<Dat, Option<GuiDat>>,
    pub texts: Option<wusel_formats::text::Texts>,
    names: Vec<String>,
    pub screen: Option<Sp>,
    progress: Progress,
    difficulty: u8,
    /// Briefing: story scroll, tips shown.
    scroll: usize,
    tips: bool,
    /// Lines of the story text (for scrolling).
    story_lines: usize,
    free: Free,
    saves: Vec<SaveEntry>,
    save_scroll: usize,
    save_sel: Option<usize>,
    pub result: Option<GameResult>,
    look: Look,
    /// Shared 256×256 preview sprite and the map it shows.
    preview: Option<(SpriteRef, PathBuf)>,
    /// Pointer in design coordinates.
    pointer: (f32, f32),
    /// The name of what is under the pointer.
    pub label: crate::label::Label,
    /// Tutorial button under the pointer (its explanation is shown).
    tutorial_hover: Option<usize>,
    pub status: String,
    /// The account's savegames not on this machine (cloud.rs).
    pub cloud_saves: Vec<crate::platform::RemoteSave>,
    /// The account row of the game set-up (account_row.rs).
    account: Option<Box<dyn crate::platform::AccountRow>>,
    rnd: Rnd,
}

impl SpMenu {
    pub fn new(game_dir: &Path) -> Self {
        let (texts, names) = crate::settings::load_texts(game_dir);
        let s = crate::settings::get();
        SpMenu {
            game_dir: game_dir.to_path_buf(),
            dats: HashMap::new(),
            texts,
            names,
            screen: None,
            progress: Progress::load(),
            account: None,
            rnd: Rnd::new(),
            cloud_saves: Vec::new(),
            difficulty: s.difficulty,
            scroll: 0,
            tips: true,
            story_lines: 0,
            free: Free {
                cat: 0,
                list: Vec::new(),
                scroll: 0,
                sel: None,
                info: HashMap::new(),
                players: 2,
                teams: 2,
                setup: 0,
                resources: 2,
                mode: 1,
                name: tr!("sp-default-game-name"),
                sort: 0,
                asc: true,
                slots: Vec::new(),
                row: 0,
                // the launcher's party (Who plays?) sets the number of views
                split: if Self::split_offered() { crate::platform::get().party().len().max(1).clamp(1, 4) as u8 } else { 1 },
                split_shared: false,
                search: Default::default(),
            },
            saves: Vec::new(),
            save_scroll: 0,
            save_sel: None,
            result: None,
            look: Look { second: true, first: 0, player: None },
            preview: None,
            pointer: (0.0, 0.0),
            label: Default::default(),
            tutorial_hover: None,
            status: String::new(),
        }
    }

    pub fn text(&self, name: &str) -> String {
        self.texts
            .as_ref()
            .and_then(|t| t.by_name(name))
            .filter(|t| !t.is_empty() && !t.starts_with('<') && *t != "???")
            .unwrap_or("")
            .to_string()
    }

    fn text_or(&self, name: &str, fallback: &str) -> String {
        let t = self.text(name);
        if t.is_empty() {
            fallback.to_string()
        } else {
            t
        }
    }

    fn text_id(&self, id: u16) -> String {
        self.texts.as_ref().map(|t| t.get(id as usize).to_string()).unwrap_or_default()
    }

    fn tip(&self, id: u16) -> String {
        if id == 0xFFFF {
            return String::new();
        }
        self.texts
            .as_ref()
            .map(|t| t.get(id as usize))
            .filter(|t| !t.starts_with('<') && *t != "???")
            .unwrap_or("")
            .to_string()
    }

    fn dat(&mut self, d: Dat) -> Option<&GuiDat> {
        let dir = self.game_dir.join("Menu");
        self.dats
            .entry(d)
            .or_insert_with(|| {
                let p = wusel_formats::text::find_ci(&dir, d.file())?;
                let mut dat = GuiDat::open(&p).map_err(|e| log::warn!("{}: {e}", d.file())).ok()?;
                if d == Dat::Start {
                    crate::end_table::add(&mut dat);
                }
                Some(dat)
            })
            .as_ref()
    }

    fn container(&mut self, d: Dat, i: usize) -> Option<Container> {
        self.dat(d)?.containers.get(i)?.clone()
    }

    /// Open a screen (resets per-screen state).
    pub fn open(&mut self, s: Sp) {
        match &s {
            // the briefing opens with the tips hidden (the original's
            // InitGuiDlgMainBriefing clears the tips text)
            Sp::Briefing { .. } | Sp::FreeBriefing => {
                self.scroll = 0;
                self.tips = false;
            }
            Sp::Load => {
                self.saves = list_saves();
                // the account's savegames from other machines, after the local ones
                for c in &self.cloud_saves {
                    self.saves.push(SaveEntry {
                        cloud: Some(c.name.clone()),
                        path: PathBuf::new(),
                        name: tr!("sp-cloud-save", title = c.title.as_str()),
                        date: format_time(std::time::UNIX_EPOCH + std::time::Duration::from_secs(c.updated_at.max(0) as u64)),
                        modified: std::time::UNIX_EPOCH,
                    });
                }
                self.save_scroll = 0;
                self.save_sel = (!self.saves.is_empty()).then_some(0);
            }
            Sp::FreeMaps if self.free.list.is_empty() => self.load_category(0),
            Sp::Tutorials => self.tutorial_hover = Some(0),
            // the screen's values are reset on entry, with a new seed
            Sp::RandomMap => self.rnd = Rnd::new(),
            _ => {}
        }
        self.progress = Progress::load();
        self.status.clear();
        self.screen = Some(s);
    }

    /// The screen after a finished game.
    pub fn show_result(&mut self, r: GameResult) {
        if r.won {
            if let Some((c, i)) = r.campaign {
                if let Some(c) = campaign::by_id(c) {
                    Progress::record_win(Path::new(&c.maps[i]));
                }
            }
        }
        if let Some(t) = &r.table {
            self.look = t.look();
        }
        let first = if r.table.is_some() { Sp::Table } else { Sp::Result };
        self.result = Some(r);
        self.open(first);
    }

    fn table(&self) -> Option<&Table> {
        self.result.as_ref()?.table.as_ref()
    }

    /// After the numbers: the last mission of a tribe has a picture of its own.
    fn after_table(&mut self) -> Option<SpAction> {
        let last = |(c, i): (&str, usize)| campaign::by_id(c).is_some_and(|c| c.pack == Pack::Base && c.id != "dark" && i + 1 == c.maps.len());
        if self.result.as_ref().is_some_and(|r| r.won && r.campaign.is_some_and(last)) {
            self.open(Sp::Result);
            return None;
        }
        self.after_result()
    }

    /// Where the end-of-game screen leads.
    fn after_result(&mut self) -> Option<SpAction> {
        let r = self.result.take()?;
        if r.tutorial {
            self.open(Sp::Tutorials);
            return None;
        }
        let Some((cid, i)) = r.campaign else {
            self.screen = None;
            return Some(SpAction::Main);
        };
        let c = campaign::by_id(cid)?;
        if r.won && i + 1 < c.maps.len() {
            self.open(Sp::Briefing {
                campaign: c.id,
                mission: i + 1,
            });
        } else {
            self.open(list_screen(&c));
        }
        None
    }

    fn set_difficulty(&mut self, d: u8) {
        self.difficulty = d;
        crate::settings::update(|s| s.difficulty = d);
    }

    // ---- free maps ----

    fn load_category(&mut self, cat: u8) {
        let sub = ["Singleplayer", "Multiplayer", "User"][cat as usize % 3];
        let mut list: Vec<PathBuf> = wusel_formats::text::find_ci(&self.game_dir.join("Map"), sub)
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")))
                    .collect()
            })
            .unwrap_or_default();
        self.free.cat = cat;
        // the local screen lists only solo maps
        list.retain(|p| self.info(p).solo());
        self.free.list = list;
        self.sort_maps();
        self.free.scroll = 0;
        self.free.sel = None;
        if !self.free.list.is_empty() {
            self.select_map(0);
        }
    }

    /// Stable sort by the current key; ties fall through to the next keys
    /// cyclically.
    fn sort_maps(&mut self) {
        let mut list = std::mem::take(&mut self.free.list);
        let keyed: Vec<(PathBuf, String, u32, usize, [bool; 4])> = list
            .drain(..)
            .map(|p| {
                let i = self.info(&p);
                let n = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                (p, n, i.size, i.tribes.len(), i.modes())
            })
            .collect();
        let (k0, asc) = (self.free.sort, self.free.asc);
        let mut v = keyed;
        v.sort_by(|a, b| {
            use std::cmp::Ordering::Equal;
            for d in 0..6u8 {
                let o = match (k0 + d) % 6 {
                    0 => a.1.cmp(&b.1),
                    1 => a.2.cmp(&b.2),
                    2 => a.3.cmp(&b.3),
                    3 => b.4[0].cmp(&a.4[0]),
                    4 => b.4[3].cmp(&a.4[3]),
                    _ => Equal,
                };
                if o != Equal {
                    return if asc { o } else { o.reverse() };
                }
            }
            Equal
        });
        self.free.list = v.into_iter().map(|x| x.0).collect();
    }

    fn info(&mut self, p: &Path) -> MapInfo {
        if let Some(i) = self.free.info.get(p) {
            return i.clone();
        }
        let german = crate::settings::language() == wusel_formats::text::Language::GERMAN;
        let i = read_map_info(p, self.texts.as_ref(), german);
        self.free.info.insert(p.to_path_buf(), i.clone());
        i
    }

    fn select_map(&mut self, i: usize) {
        let Some(p) = self.free.list.get(i).cloned() else {
            return;
        };
        self.free.sel = Some(i);
        let info = self.info(&p);
        self.free.players = info.tribes.len().max(1);
        self.free.resources = info.resources;
        self.free.setup = 0;
        self.free.teams = info.team_count();
        self.free.mode = info.initial_mode();
    }

    // ---- random maps ----

    fn random_states(&mut self, st: &mut HashMap<u16, MCtl>) {
        let txt = |st: &mut HashMap<u16, MCtl>, id: u16, s: String| {
            st.entry(id).or_default().text = Some(s);
        };
        for (id, t) in [
            (1962u16, 2991u16),
            (1963, 2993),
            (1967, 2997),
            (1971, 2996),
            (1974, 2990),
            (1978, 2992),
            (1982, 2994),
            (1984, 2017),
            (1986, 2050),
            (1990, 2062),
            (1994, 2073),
            (1995, 2053),
        ] {
            let s = self.text_id(t);
            txt(st, id, s);
        }
        let r = &self.rnd;
        let size = match r.p.size {
            1024 => 3278,
            s => 3279 + (s as u16 - 256) / 64,
        };
        let mirror = [3276u16, 3277, 3275, 3274][r.p.mirror as usize & 3];
        let land = 3265 + (r.p.land as u16 / 10).saturating_sub(1);
        let amount = |v: u32| match v {
            1 | 5 => 2056u16,
            3 | 15 => 2046,
            _ => 2049,
        };
        let mode = match r.mode {
            3 => 2042u16,
            5 => 2043,
            _ => 2040,
        };
        let cursor = |field: u16, s: &str| if r.edit == Some(field) { format!("{s}_") } else { s.to_string() };
        let vals = [
            (1964u16, self.text_id(size)),
            (1968, self.text_id(mirror)),
            (1975, self.text_id(land)),
            (1979, self.text_id(amount(r.p.minerals))),
            (2000, self.text_id(amount(r.resources as u32))),
            (1987, self.text_id(mode)),
            (1991, r.p.players.to_string()),
            (1997, r.teams.to_string()),
            (1972, cursor(1972, &r.seed_text)),
            (1983, cursor(1983, &r.key)),
            (1985, self.free.name.clone()),
        ];
        let (key_ok, mode5, mode3) = (r.key_ok, r.mode == 5, r.mode == 3);
        for (id, v) in vals {
            txt(st, id, v);
        }
        st.entry(2005).or_default().disabled = !key_ok;
        // free settle: one player, no teams; economy: two teams
        for id in [1992u16, 1993] {
            st.entry(id).or_default().disabled = mode5;
        }
        for id in [1998u16, 1999] {
            st.entry(id).or_default().disabled = mode5 || mode3;
        }
        // the preview shows only once made; not here: clipboard, the
        // Mission CD 2 textures
        let shown = self.rnd.preview.is_some();
        st.entry(2022).or_default().hidden = !shown;
        st.entry(2006).or_default().disabled = !key_ok;
        for id in [2020u16, 2021, 2025, 2026] {
            st.entry(id).or_default().hidden = true;
        }
        st.entry(2016).or_default().pressed = true;
    }

    fn random_click(&mut self, id: u16) -> Option<SpAction> {
        if !matches!(id, 1972 | 1983) {
            self.field_done();
        }
        let r2 = &mut self.rnd;
        let p = &mut r2.p;
        let mut changed = true;
        match id {
            1965 => p.size = p.size.saturating_sub(64).max(256),
            1966 => p.size = (p.size + 64).min(1024),
            1969 => p.mirror = p.mirror.saturating_sub(1),
            1970 => p.mirror = (p.mirror + 1).min(3),
            1977 => p.land = p.land.saturating_sub(10).max(10),
            1976 => p.land = (p.land + 10).min(90),
            1980 => p.minerals = p.minerals.saturating_sub(5).max(5),
            1981 => p.minerals = (p.minerals + 5).min(15),
            1973 => p.seed = Rnd::new().p.seed,
            1992 => p.players = p.players.saturating_sub(1).max(2),
            1993 => p.players = (p.players + 1).min(8),
            1998 => r2.teams = r2.teams.saturating_sub(1).max(2),
            1999 => r2.teams = (r2.teams + 1).min(r2.p.players),
            2001 => r2.resources = r2.resources.saturating_sub(1).max(1),
            2002 => r2.resources = (r2.resources + 1).min(3),
            1988 | 1989 => {
                let cycle = [1u8, 3, 5];
                let i = cycle.iter().position(|&m| m == r2.mode).unwrap_or(0);
                r2.mode = cycle[if id == 1989 { (i + 1) % 3 } else { (i + 2) % 3 }];
                match r2.mode {
                    5 => (r2.p.players, r2.teams) = (1, 1),
                    _ => (r2.p.players, r2.teams) = (2, 2),
                }
            }
            1972 | 1983 => {
                r2.edit = Some(id);
                if id == 1983 {
                    r2.key.clear();
                } else {
                    r2.seed_text.clear();
                }
                changed = false;
            }
            2004 => {
                self.open(Sp::FreeMaps);
                return None;
            }
            2017..=2019 => {
                self.open(Sp::FreeMaps);
                self.load_category((id - 2017) as u8);
                return None;
            }
            2005 => {
                self.random_ok();
                return None;
            }
            2006 if r2.key_ok => {
                r2.preview = Some(wusel_match::setup::random::path_of(&r2.p));
                changed = false;
            }
            _ => changed = false,
        }
        if changed {
            self.rnd.changed();
        }
        None
    }

    /// OK: the map `RD_<key>` with the screen's settings, then the game
    /// settings.
    fn random_ok(&mut self) {
        let r = &self.rnd;
        if !r.key_ok {
            return;
        }
        let path = wusel_match::setup::random::path_of(&r.p);
        let (players, teams, mode, resources) = (r.p.players as usize, r.teams as usize, r.mode, r.resources);
        let i = match self.free.list.iter().position(|q| *q == path) {
            Some(i) => i,
            None => {
                self.free.list.push(path);
                self.free.list.len() - 1
            }
        };
        self.select_map(i);
        self.free.players = players;
        self.free.teams = teams;
        self.free.mode = mode;
        self.free.resources = resources;
        self.open_game_settings();
    }

    /// The seed or key field has the keyboard.
    pub fn field_typing(&self) -> bool {
        self.screen == Some(Sp::RandomMap) && self.rnd.edit.is_some()
    }

    /// A key typed into the seed or key field (Enter commits).
    pub fn field_char(&mut self, c: char) {
        let r = &mut self.rnd;
        let done = match (r.edit, c) {
            (Some(_), '\r' | '\n') => true,
            (Some(1972), '0'..='9') if r.seed_text.len() < 6 => {
                r.seed_text.push(c);
                false
            }
            (Some(1983), c) if c.is_ascii_alphanumeric() && r.key.len() < 8 => {
                r.key.push(c.to_ascii_uppercase());
                r.key.len() == 8
            }
            _ => false,
        };
        if done {
            self.field_done();
        }
    }

    pub fn field_backspace(&mut self) {
        let r = &mut self.rnd;
        match r.edit {
            Some(1972) => drop(r.seed_text.pop()),
            Some(1983) => drop(r.key.pop()),
            _ => {}
        }
    }

    /// Leave the field: a seed is taken (empty = 0), a key applied if it
    /// is valid; an invalid key turns OK off.
    pub fn field_done(&mut self) {
        let r = &mut self.rnd;
        match r.edit.take() {
            Some(1972) => {
                r.p.seed = r.seed_text.parse().unwrap_or(0).min(999_999);
                r.changed();
            }
            Some(1983) => match wusel_game::randmap::Params::from_key(&r.key) {
                Some(p) => {
                    r.p = p;
                    r.changed();
                }
                None => r.key_ok = false,
            },
            _ => {}
        }
    }

    /// Mode change: reset players and teams.
    fn set_mode(&mut self, mode: u8, info: &MapInfo) {
        let n = info.tribes.len().max(1);
        self.free.mode = mode;
        match mode {
            3 => {
                self.free.teams = 2;
                self.free.players = n;
            }
            5 => {
                self.free.teams = 1;
                self.free.players = 1;
            }
            _ => {
                self.free.teams = n;
                self.free.players = n;
            }
        }
    }

    /// Map settings OK: build the game settings slots.
    fn open_game_settings(&mut self) {
        let Some(p) = self.free.sel.and_then(|i| self.free.list.get(i)).cloned() else {
            return;
        };
        let info = self.info(&p);
        let teams = self.free.teams.max(1) as u8;
        let ai = if self.difficulty == 0 { 2 } else { 3 };
        let names = load_ai_names(&self.game_dir);
        self.free.slots = (0..self.free.players.min(info.tribes.len()).max(1))
            .map(|i| {
                let t = info.tribes.get(i).copied().unwrap_or(255);
                let team = info
                    .setups
                    .first()
                    .and_then(|s| s.1.get(i).copied())
                    .unwrap_or(i as u8)
                    % teams;
                let name = if i == 0 {
                    tr!("sp-player")
                } else {
                    match info.names.get(i).filter(|n| !n.is_empty()) {
                        Some(n) => n.clone(),
                        None => tr!(
                            "sp-ai-slot",
                            name = &names.get(i).cloned().unwrap_or_else(|| tr!("sp-ai-player"))
                        ),
                    }
                };
                GsSlot {
                    race: if t == 255 { 5 } else { t.min(4) },
                    race_free: t == 255,
                    team,
                    colour: i as u8,
                    kind: if i == 0 { 1 } else { ai },
                    name,
                }
            })
            .collect();
        self.free.row = 0;
        // vanilla mode: no account row (the original has no accounts)
        if self.account.is_none() && !crate::vanilla() {
            self.account = crate::platform::get().account_row(None);
        }
        let name = match &self.account {
            Some(a) => a.seat_name(),
            None => crate::platform::get().player_name(),
        };
        if let Some(g) = self.free.slots.first_mut() {
            g.name = name;
        }
        self.open(Sp::GameSettings);
    }

    /// A different account was chosen: its name and stored tribe.
    fn account_applied(&mut self, a: Option<crate::platform::AccountApplied>) {
        let Some(acct) = &self.account else { return };
        let name = acct.seat_name();
        if let Some(g) = self.free.slots.first_mut() {
            g.name = name;
            if let (Some(t), true) = (a.and_then(|a| a.tribe), g.race_free) {
                if [0, 1, 2, 4, 5].contains(&t) {
                    g.race = t;
                }
            }
        }
    }

    /// The account row is typing a name or link code (it takes the keys).
    pub fn account_typing(&self) -> bool {
        self.screen == Some(Sp::GameSettings) && self.account.as_ref().is_some_and(|a| a.typing())
    }

    /// Keyboard input for the account row's entry.
    pub fn account_input(&mut self, i: crate::input::TextInput) {
        if let Some(a) = self.account.as_mut() {
            let applied = a.input(i);
            self.account_applied(applied);
        }
    }

    /// The solo maps for a quick free game (a random first game, a
    /// platform's mode page): free single-player maps for two or more players, no
    /// developers' test maps (zz_*).
    pub fn quick_maps(game_dir: &Path) -> Vec<QuickMap> {
        let german = crate::settings::language() == wusel_formats::text::Language::GERMAN;
        let mut maps: Vec<QuickMap> = wusel_formats::text::find_ci(&game_dir.join("Map"), "Singleplayer")
            .and_then(|d| std::fs::read_dir(d).ok())
            .into_iter()
            .flat_map(|rd| rd.flatten().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")))
            .filter(|p| {
                !p.file_name().is_some_and(|f| f.to_string_lossy().to_ascii_lowercase().starts_with("zz_"))
            })
            .filter_map(|p| {
                let i = read_map_info(&p, None, german);
                if !i.solo() || i.tribes.len() < 2 {
                    return None;
                }
                let modes = i.modes().iter().zip([1u8, 2, 3, 5]).filter(|(ok, _)| **ok).map(|(_, m)| m).collect();
                let name = p.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
                let fixed_tribe = i.tribes.first().copied().filter(|t| *t <= 4);
                Some(QuickMap { path: p, name, players: i.tribes.len(), modes, resources: i.resources, fixed_tribe })
            })
            .collect();
        maps.sort_by_key(|m| m.name.to_ascii_lowercase());
        maps
    }

    /// A quick free game when nothing was played yet: a random solo
    /// map that allows conflict, the player against one computer opponent.
    pub fn random_free_game(game_dir: &Path) -> Option<Launch> {
        let maps: Vec<QuickMap> = Self::quick_maps(game_dir).into_iter().filter(|m| m.modes.contains(&1)).collect();
        if maps.is_empty() {
            return None;
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize ^ d.as_secs() as usize);
        let map = &maps[seed % maps.len()];
        let n = map.players;
        let slots = (0..n)
            .map(|i| match i {
                0 => Slot { team: 1, kind: 1 },
                1 => Slot { team: 2, kind: 3 },
                _ => Slot { team: 0, kind: 0 },
            })
            .collect();
        let all = quick_tribes();
        let tribes = (0..n).map(|i| all[(seed / 7 + i * 3) % all.len()]).collect();
        Some(Launch {
            map: map.path.clone(),
            difficulty: 0,
            slots: Some(slots),
            tribes,
            start_resources: Some(map.resources),
            mode: Some(1),
            views: Vec::new(),
            changes: crate::options::numbers(GameId::S4),
        })
    }

    fn free_launch(&mut self) -> Option<Launch> {
        let p = self.free.list.get(self.free.sel?)?.clone();
        if let Some(a) = self.account.as_mut() {
            a.commit();
        }
        let info = self.info(&p);
        let n = info.tribes.len();
        if n == 0 || self.free.slots.is_empty() {
            self.status = tr!("sp-no-slots");
            return None;
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.subsec_nanos() as usize);
        let slots = (0..n)
            .map(|i| match self.free.slots.get(i) {
                Some(g) => Slot {
                    team: g.team + 1,
                    kind: g.kind,
                },
                None => Slot { team: 0, kind: 0 },
            })
            .collect();
        // random races: Roman, Viking, Maya or Trojan
        let tribes = (0..n)
            .map(|i| match self.free.slots.get(i).map(|g| g.race) {
                Some(5) | None => [0u8, 1, 2, 4][(seed / 7 + i * 3) % 4],
                Some(r) => r,
            })
            .collect();
        // split screen: the further views play seats 2.. (human) or
        // player 1's tribe together
        let split = (self.free.split.max(1) as usize).min(if self.free.split_shared { 4 } else { n });
        let mut slots: Vec<Slot> = slots;
        let views: Vec<u8> = (1..split)
            .map(|i| {
                if self.free.split_shared {
                    1
                } else {
                    slots[i].kind = 1;
                    slots[i].team = slots[i].team.max(1);
                    i as u8 + 1
                }
            })
            .collect();
        Some(Launch {
            map: p,
            difficulty: self.difficulty,
            slots: Some(slots),
            tribes,
            start_resources: Some(self.free.resources),
            mode: Some(self.free.mode),
            views,
            changes: crate::options::numbers(GameId::S4),
        })
    }

    // ---- input ----

    pub fn pointer(&mut self, x: f32, y: f32) {
        self.pointer = (x, y);
        let on = self.place().and_then(|(dat, ci)| {
            let c = self.container(dat, ci)?;
            // everything with a name of its own, not only buttons
            let under = |k: &&Control| crate::painter::inside([f32::from(k.x), f32::from(k.y), f32::from(k.width), f32::from(k.height)], x, y);
            let k = c.controls.iter().rev().filter(under).find(|k| k.tooltip != 0xFFFF || self.screen == Some(Sp::Table))?;
            Some((ci as u64) << 16 | u64::from(k.id))
        });
        self.label.moved(on, (x, y));
    }

    /// The free-game map list takes the keyboard (`map_search` option).
    fn map_keys(&self) -> bool {
        self.screen == Some(Sp::FreeMaps) && crate::options::on("map_search")
    }

    fn select_and_show(&mut self, i: usize) {
        self.free.scroll = crate::mapsearch::scroll_to(i, self.free.scroll, 7);
        self.select_map(i);
    }

    /// A navigation key on the map list or the table after a match; false if it is not taken.
    pub fn map_key(&mut self, k: crate::settings_ui::Key) -> bool {
        if self.screen == Some(Sp::Table) {
            if let Some(t) = self.result.as_ref().and_then(|r| r.table.as_ref()) {
                t.key(&mut self.look, k);
            }
            return true;
        }
        if !self.map_keys() {
            return false;
        }
        match crate::mapsearch::step(k, self.free.sel, self.free.list.len(), 7) {
            Some(i) => {
                self.select_and_show(i);
                true
            }
            None => false,
        }
    }

    /// A typed character on the map list (Enter goes on to the game
    /// settings); false if it is not taken.
    pub fn map_char(&mut self, c: char) -> bool {
        if !self.map_keys() {
            return false;
        }
        if c == '\n' || c == '\r' {
            if self.free.sel.is_some() {
                self.open_game_settings();
            }
            return true;
        }
        let names: Vec<String> = self
            .free
            .list
            .iter()
            .map(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default())
            .collect();
        if let Some(i) = self.free.search.type_char(c, &names, self.free.sel) {
            self.select_and_show(i);
        }
        true
    }

    pub fn scroll_wheel(&mut self, lines: i32) {
        match self.screen {
            Some(Sp::FreeMaps) => {
                let max = self.free.list.len().saturating_sub(7) as i32;
                self.free.scroll = (self.free.scroll as i32 - lines).clamp(0, max) as usize;
            }
            Some(Sp::Load) => {
                let max = self.saves.len().saturating_sub(17) as i32;
                self.save_scroll = (self.save_scroll as i32 - lines).clamp(0, max) as usize;
            }
            Some(Sp::Table) => {
                if let Some(t) = self.result.as_ref().and_then(|r| r.table.as_ref()) {
                    t.scroll(&mut self.look, lines);
                }
            }
            Some(Sp::Briefing { .. }) => {
                self.scroll =
                    (self.scroll as i32 - lines).clamp(0, self.story_lines as i32) as usize;
            }
            _ => {}
        }
    }

    /// The (DAT, container) of the current screen.
    fn place(&self) -> Option<(Dat, usize)> {
        Some(match self.screen.as_ref()? {
            Sp::LocalType => (Dat::Start, 7),
            Sp::ThreeRaces => (Dat::Start, 8),
            Sp::Dark => (Dat::Start, 9),
            Sp::Tutorials => (Dat::Start, 11),
            Sp::Pack(d, c) => (*d, *c),
            Sp::Briefing { campaign, .. } => {
                let b = brief_ids(campaign::by_id(campaign)?.pack);
                (b.dat, b.container)
            }
            Sp::Load => (Dat::Start, 6),
            Sp::FreeMaps => (Dat::Start, 18),
            Sp::GameSettings => (Dat::Start, 19),
            Sp::FreeBriefing => (Dat::Start, 10),
            Sp::Options => (Dat::Start, 20),
            Sp::Result => (Dat::Start, 12),
            Sp::Table => (Dat::Start, self.table()?.page(&self.look)),
            Sp::RandomMap => (Dat::MissionCd, 7),
        })
    }

    /// Control states of the current screen (texts, hidden, disabled).
    fn states(&mut self) -> HashMap<u16, MCtl> {
        if self.screen == Some(Sp::Table) {
            return self.table().map(|t| t.states(&self.look, |n| self.text_id(n))).unwrap_or_default();
        }
        let mut st: HashMap<u16, MCtl> = HashMap::new();
        let Some((dat, ci)) = self.place() else {
            return st;
        };
        let Some(c) = self.container(dat, ci) else {
            return st;
        };
        let txt = |st: &mut HashMap<u16, MCtl>, id: u16, s: String| {
            st.entry(id).or_default().text = Some(s);
        };
        let hide = |st: &mut HashMap<u16, MCtl>, id: u16| {
            st.entry(id).or_default().hidden = true;
        };
        if let Some((id, name)) = heading(dat, ci) {
            let t = self.text(name);
            txt(&mut st, id, t);
        }
        if let Some((easy, normal)) = difficulty_radios(dat, ci) {
            st.entry(easy).or_default().pressed = self.difficulty == 0;
            st.entry(normal).or_default().pressed = self.difficulty != 0;
            let label = match (dat, ci) {
                (Dat::Start, 7) => Some(2405),
                (Dat::AddOn, 0) => Some(75),
                (Dat::MissionCd, 0) => Some(1922),
                _ => None,
            };
            if let Some(l) = label {
                // the add-on hubs use text 888
                let t = if dat == Dat::Start {
                    self.text("GUI_S4S_DIFF_TT")
                } else {
                    self.text_id(888)
                };
                txt(&mut st, l, t);
            }
        }
        // mission buttons: captions and locks
        for (id, cid, i) in mission_buttons(dat, ci) {
            let Some(camp) = campaign::by_id(cid) else {
                continue;
            };
            let k = c.controls.iter().find(|k| k.id == id);
            if k.is_some_and(|k| k.kind == 13) {
                let t = match mission_caption(cid, i) {
                    Some(Caption::Name(n)) => self.text(&n),
                    Some(Caption::Id(t)) => self.text_id(t),
                    None => self.text(&camp.title_name(i)),
                };
                txt(&mut st, id, t);
            }
            // locked missions are only disabled; won ones are not marked, a
            // missing map is reported by the briefing's OK
            st.entry(id).or_default().disabled = !self.progress.unlocked(&camp, i);
        }
        // the Mission CD's bonus mission shows once every Mission CD
        // mission is won
        if (dat, ci) == (Dat::MissionCd, 0) {
            let all = ["md_dark", "md_historical", "md_conquer", "md_eco", "md_conflict"]
                .iter()
                .filter_map(|c| campaign::by_id(c))
                .all(|c| c.maps.iter().all(|m| self.progress.has_won(m)));
            if !all {
                hide(&mut st, 1917);
            }
        }
        match self.screen.clone() {
            // the local-type screen's picture buttons carry no text in
            // the original (InitGuiDlgMainLocalType sets only 2402/2405)
            Some(Sp::LocalType) => {}
            Some(Sp::Tutorials) => {
                for i in 0..12usize {
                    let name = if i == 11 {
                        "GUI_S4S_TTORIAL_12_TT".to_string()
                    } else {
                        format!("GUI_S4S_TTORIAL{}_TT", i + 1)
                    };
                    let t = self.text_or(&name, &format!("Tutorial {}", i + 1));
                    txt(&mut st, 2798 + i as u16, t);
                    if campaign::tutorial_path(&self.game_dir, i + 1).is_none() {
                        st.entry(2798 + i as u16).or_default().disabled = true;
                    }
                }
                if let Some(i) = self.tutorial_hover {
                    let t = self.text(&format!("GUI_S4S_TTEXP{}_TT", i + 1));
                    txt(&mut st, 2819, t);
                }
            }
            // the bonus campaign picture is hidden on every open
            Some(Sp::Pack(Dat::AddOn, 0)) => hide(&mut st, 76),
            Some(Sp::Briefing { campaign, mission }) => {
                let Some(camp) = campaign::by_id(campaign) else {
                    return st;
                };
                let b = brief_ids(camp.pack);
                let t = self.text_id(880);
                txt(&mut st, b.heading, t);
                let t = self.text(&camp.title_name(mission));
                txt(&mut st, b.title, t);
                // no campaign caption, no map preview; the mission picture
                // only together with the tips
                let covered = matches!(camp.pack, Pack::Base | Pack::AddOn | Pack::MissionCd);
                if covered {
                    hide(&mut st, b.caption);
                    hide(&mut st, b.preview);
                } else {
                    let t = self.text(camp.caption);
                    txt(&mut st, b.caption, t);
                }
                match mission_picture(campaign) {
                    Some(first) if self.tips => {
                        st.entry(b.picture).or_default().image = Some((first + mission as u16, 0));
                    }
                    _ => hide(&mut st, b.picture),
                }
                let t = self.text(&camp.briefing_name(mission));
                txt(&mut st, b.briefing, t);
                // the story is drawn by `render` (scrolling)
                if self.tips {
                    let t = self.text(&camp.tips_name(mission));
                    txt(&mut st, b.tips, t);
                }
                st.entry(b.toggle).or_default().pressed = self.tips;
            }
            Some(Sp::Load) => {
                let t = self.text_or("GUI_S4S_GS_GANAM_TT", "Name");
                txt(&mut st, 2343, t);
                let t = self.text_or("GUI_CAPTION_MENU_SAVE_TIME", "Saved On:");
                txt(&mut st, 2344, t);
                for row in 0..17u16 {
                    match self.saves.get(self.save_scroll + row as usize) {
                        Some(s) => {
                            txt(&mut st, 2345 + row, s.name.clone());
                            txt(&mut st, 2362 + row, s.date.clone());
                            if self.save_sel == Some(self.save_scroll + row as usize) {
                                st.entry(2345 + row).or_default().pressed = true;
                            }
                        }
                        None => {
                            hide(&mut st, 2345 + row);
                            hide(&mut st, 2362 + row);
                        }
                    }
                }
                if self.save_sel.is_none() {
                    st.entry(2342).or_default().disabled = true;
                }
            }
            Some(Sp::FreeMaps) => self.free_states(&mut st, &c),
            Some(Sp::RandomMap) => self.random_states(&mut st),
            Some(Sp::GameSettings) => self.game_settings_states(&mut st),
            Some(Sp::FreeBriefing) => {
                let [title, sub, _, tips] = self.free_briefing_texts();
                let t = self.text_id(880);
                txt(&mut st, 2054, t);
                txt(&mut st, 2068, title);
                txt(&mut st, 2069, sub);
                hide(&mut st, 2072);
                if self.tips {
                    txt(&mut st, 2058, tips);
                }
                st.entry(2073).or_default().pressed = self.tips;
            }
            Some(Sp::Options) => {
                let t = self.text_or("GUI_MAIN_OPT_TT", "Options");
                txt(&mut st, 2511, t);
                txt(&mut st, 2510, self.text_or("GUI_S_OK_TT", "OK"));
                hide(&mut st, 2519);
            }
            Some(Sp::Result) => {
                if let Some(r) = &self.result {
                    let t = if r.won {
                        self.text_or("GUI_SYS_GAME_WON", "You have won!")
                    } else {
                        self.text_or("GUI_SYS_GAME_LOST", "You have lost!")
                    };
                    txt(&mut st, 2552, t);
                }
            }
            _ => {}
        }
        st
    }

    /// Map settings screen (start container 18).
    fn free_states(&mut self, st: &mut HashMap<u16, MCtl>, _c: &Container) {
        let txt = |st: &mut HashMap<u16, MCtl>, id: u16, s: String| {
            st.entry(id).or_default().text = Some(s);
        };
        txt(st, 2474, self.text_id(2033));
        for (id, t) in [(2416, 2017), (2444, 2062), (2448, 2073), (2481, 2050), (2482, 2053), (2483, 2055)] {
            let s = self.text_id(t);
            txt(st, id, s);
        }
        // the preview toggle is hidden by every refresh; no random maps
        for id in [2505, 2506] {
            st.entry(id).or_default().hidden = true;
        }
        for (i, id) in [2449u16, 2450, 2451].iter().enumerate() {
            st.entry(*id).or_default().pressed = self.free.cat as usize == i;
        }
        for row in 0..7usize {
            let i = self.free.scroll + row;
            let r = row as u16;
            let ids = [2417 + r, 2434 + r, 2424 + r, 2453 + r, 2460 + r, 2467 + r];
            match self.free.list.get(i).cloned() {
                Some(p) => {
                    let info = self.info(&p);
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let n = info.tribes.len();
                    let players = if info.u1() && info.u2() { format!("1-{n}") } else { n.to_string() };
                    txt(st, ids[0], stem);
                    txt(st, ids[1], format!(" {} ", info.size));
                    txt(st, ids[2], players);
                    let font = if self.free.sel == Some(i) { 2 } else { 1 };
                    for id in &ids[..3] {
                        st.entry(*id).or_default().font = Some(font);
                    }
                    let m = info.modes();
                    st.entry(ids[3]).or_default().hidden = !m[0];
                    st.entry(ids[4]).or_default().hidden = !m[3];
                    st.entry(ids[5]).or_default().hidden = !m[2];
                }
                None => {
                    for id in ids {
                        st.entry(id).or_default().hidden = true;
                    }
                }
            }
        }
        let info = self
            .free
            .sel
            .and_then(|i| self.free.list.get(i).cloned())
            .map(|p| self.info(&p))
            .unwrap_or_default();
        let has = self.free.sel.is_some();
        txt(st, 2452, self.free.name.clone());
        let res = match self.free.resources {
            1 => self.text_id(2056),
            3 => self.text_id(2046),
            _ => self.text_id(2049),
        };
        txt(st, 2485, if has { res } else { String::new() });
        let mode = match self.free.mode {
            2 => self.text_id(2041),
            3 => self.text_id(2042),
            5 => self.text_id(2043),
            _ => self.text_id(2040),
        };
        txt(st, 2484, if has { mode } else { String::new() });
        let setup = info.setups.get(self.free.setup).map(|s| s.0.clone()).unwrap_or_default();
        txt(st, 2486, setup);
        txt(st, 2443, if has { self.free.players.to_string() } else { "0".into() });
        txt(st, 2447, if has { self.free.teams.to_string() } else { "0".into() });
        let m = info.modes();
        let multi_mode = [m[0], m[3], m[2]].iter().filter(|&&x| x).count() > 1;
        let free_settle = self.free.mode == 5;
        for (ids, on) in [
            ([2489, 2490], info.u0()),
            ([2487, 2488], multi_mode),
            ([2491, 2492], info.setups.len() > 1),
            ([2441, 2442], info.u1() && info.u2() && !free_settle),
            ([2445, 2446], info.u1() && !free_settle),
        ] {
            for id in ids {
                st.entry(id).or_default().disabled = !on;
            }
        }
        st.entry(2433).or_default().disabled = !has;
    }

    /// Game settings screen (start container 19).
    fn game_settings_states(&mut self, st: &mut HashMap<u16, MCtl>) {
        let txt = |st: &mut HashMap<u16, MCtl>, id: u16, s: String| {
            st.entry(id).or_default().text = Some(s);
        };
        let Some(p) = self.free.sel.and_then(|i| self.free.list.get(i)).cloned() else {
            return;
        };
        let info = self.info(&p);
        for (id, t) in [(2154, 2019), (2147, 2022), (2150, 2018), (2151, 2021), (2149, 2023)] {
            let s = self.text_id(t);
            txt(st, id, s);
        }
        txt(st, 2146, info.size.to_string());
        txt(st, 2145, self.free.name.clone());
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        txt(st, 2152, stem);
        let n = self.free.slots.len();
        txt(st, 2143, format!("{n} / {n}"));
        for r in 0..8usize {
            let ids = [
                2155 + r as u16,
                2163 + r as u16,
                2265 + r as u16,
                2171 + r as u16,
                2190 + r as u16,
                2257 + r as u16,
                2198 + r as u16,
                2206 + r as u16,
                2214 + r as u16,
                2222 + r as u16,
                2230 + r as u16,
            ];
            let Some(g) = self.free.slots.get(r).cloned() else {
                for id in ids {
                    st.entry(id).or_default().hidden = true;
                }
                continue;
            };
            txt(st, ids[0], (r + 1).to_string());
            // only the own row's start button (map computer slots are fixed)
            st.entry(ids[0]).or_default().disabled = r != 0;
            st.entry(ids[1]).or_default().image = Some((115 + g.team as u16, 0));
            txt(st, ids[2], g.name.clone());
            st.entry(ids[2]).or_default().font =
                Some(if r == self.free.row || g.kind == 1 { 7 } else { 9 });
            st.entry(ids[3]).or_default().image = Some((race_image(g.race), 0));
            st.entry(ids[4]).or_default().image = Some((1 + 2 * g.colour as u16, 0));
            st.entry(ids[5]).or_default().logo = Some(r as u16);
            txt(st, ids[6], "-".into());
            st.entry(ids[7]).or_default().image = Some((29, 0));
            st.entry(ids[8]).or_default().image = Some((if g.kind == 1 { 28 } else { 27 }, 0));
            let ty = match g.kind {
                2 => (93, 94),
                3 => (97, 98),
                _ => (87, 88),
            };
            let e = st.entry(ids[9]).or_default();
            e.image = Some(ty);
            e.disabled = g.kind == 1;
            st.entry(ids[10]).or_default().hidden = true;
        }
        let sel = self.free.slots.get(self.free.row).cloned();
        if let Some(g) = sel {
            st.entry(2188).or_default().image = Some((115 + g.team as u16, 0));
            st.entry(2179).or_default().image = Some((race_image(g.race), 0));
            st.entry(2189).or_default().image = Some((1 + 2 * g.colour as u16, 0));
            st.entry(2256).or_default().logo = Some(self.free.row as u16);
        }
        let own_race_free = self.free.slots.first().is_some_and(|g| g.race_free);
        for (ids, on) in [
            ([2180, 2181], info.u1()),
            ([2182, 2183], own_race_free),
            // colours and coats of arms are not configurable in the engine yet
            ([2184, 2185], false),
            ([2186, 2187], false),
        ] {
            for id in ids {
                st.entry(id).or_default().disabled = !on;
            }
        }
    }

    /// Briefing texts of the selected free map.
    fn free_briefing_texts(&self) -> [String; 4] {
        let Some(p) = self.free.sel.and_then(|i| self.free.list.get(i)) else {
            return Default::default();
        };
        let Ok(m) = wusel_match::setup::random::settlers_iv(p) else {
            return Default::default();
        };
        let german = crate::settings::language() == wusel_formats::text::Language::GERMAN;
        map_briefing(&m, self.texts.as_ref(), german)
    }

    /// Game settings clicks.
    fn game_settings_click(&mut self, id: u16) -> Option<SpAction> {
        let row = self.free.row;
        let teams = self.free.teams.max(1) as u8;
        match id {
            2141 => self.open(Sp::FreeMaps),
            2142 => {
                let [_, _, body, _] = self.free_briefing_texts();
                if !body.is_empty() && self.free.mode != 3 {
                    self.scroll = 0;
                    self.open(Sp::FreeBriefing);
                } else {
                    return self.free_launch().map(SpAction::Launch);
                }
            }
            2265..=2272 => {
                let r = (id - 2265) as usize;
                if self.free.slots.get(r).is_some_and(|g| g.kind != 1 || r == 0) {
                    self.free.row = r;
                }
            }
            2222..=2229 => {
                if let Some(g) = self.free.slots.get_mut((id - 2222) as usize) {
                    if g.kind != 1 {
                        g.kind = if g.kind == 2 { 3 } else { 2 };
                    }
                }
            }
            2180 | 2181 => {
                if let Some(g) = self.free.slots.get_mut(row) {
                    g.team = if id == 2180 { (g.team + 1) % teams } else { (g.team + teams - 1) % teams };
                }
            }
            2182 | 2183 => {
                // (the Dark Tribe has no goods for an economic contest)
                let dark = crate::options::on("dark_tribe") && self.free.mode != 3;
                if let Some(g) = self.free.slots.get_mut(row).filter(|g| g.race_free) {
                    let order: &[u8] = if dark { &[0, 1, 2, 4, 3, 5] } else { &[0, 1, 2, 4, 5] };
                    let i = order.iter().position(|&r| r == g.race).unwrap_or(0);
                    let step = if id == 2182 { 1 } else { order.len() - 1 };
                    g.race = order[(i + step) % order.len()];
                    let race = g.race;
                    // (an account knows the original's tribes only)
                    if row == 0 && race != 3 {
                        if let Some(a) = self.account.as_mut() {
                            a.save_tribe(race);
                        }
                    }
                }
            }
            _ => {}
        }
        None
    }

    /// The split screen rows of the game set-up (design pixels): views,
    /// shared or own tribes. Not on phones and tablets (no controllers
    /// there) nor in vanilla mode.
    const SPLIT_ROWS: [[f32; 4]; 2] = [[430.0, 442.0, 290.0, 24.0], [430.0, 468.0, 290.0, 24.0]];

    fn split_offered() -> bool {
        !cfg!(target_os = "android") && crate::options::on("split_screen")
    }

    /// The language changed elsewhere (the engine settings): its texts.
    pub fn reload_texts(&mut self) {
        let (t, n) = crate::settings::load_texts(&self.game_dir);
        self.texts = t;
        self.names = n;
    }

    /// Mouse click at design coordinates.
    pub fn click(&mut self, x: f32, y: f32) -> Option<SpAction> {
        self.label.clicked();
        if self.screen == Some(Sp::GameSettings) && Self::split_offered() {
            let inside = |r: [f32; 4]| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3];
            if inside(Self::SPLIT_ROWS[0]) {
                self.free.split = self.free.split.max(1) % 4 + 1;
                return None;
            }
            if self.free.split > 1 && inside(Self::SPLIT_ROWS[1]) {
                self.free.split_shared = !self.free.split_shared;
                return None;
            }
        }
        if self.screen == Some(Sp::GameSettings) {
            if let Some(applied) = self.account.as_mut().and_then(|a| a.click(x, y)) {
                self.account_applied(applied);
                return None;
            }
        }
        let (dat, ci) = self.place()?;
        if self.screen == Some(Sp::Result) {
            return self.after_result();
        }
        if self.screen == Some(Sp::Table) {
            let c = self.container(dat, ci)?;
            let id = hit(&c, &self.states(), x, y)?;
            let done = self.result.as_ref()?.table.as_ref()?.click(&mut self.look, id);
            match done {
                Click::Leave => return self.after_table(),
                Click::Copy(key) => crate::outside::copy(&key),
                Click::None => {}
            }
            return None;
        }
        if self.screen == Some(Sp::Options) {
            if let Some(a) = self.options_click(x, y) {
                return a;
            }
        }
        let c = self.container(dat, ci)?;
        let st = self.states();
        // list rows of the load screen are clickable text even when empty
        let id = hit(&c, &st, x, y)?;
        if let Some(to) = nav(dat, ci, id) {
            match to {
                Some(s) => self.open(s),
                None => {
                    self.screen = None;
                    return Some(SpAction::Main);
                }
            }
            return None;
        }
        if let Some((easy, normal)) = difficulty_radios(dat, ci) {
            if id == easy || id == normal {
                self.set_difficulty((id == normal) as u8);
                return None;
            }
        }
        if let Some((_, cid, i)) = mission_buttons(dat, ci).into_iter().find(|m| m.0 == id) {
            self.open(Sp::Briefing {
                campaign: cid,
                mission: i,
            });
            // a campaign's video plays before its briefing
            return crate::video::before_mission(cid, i).map(SpAction::Video);
        }
        match self.screen.clone()? {
            Sp::Tutorials if (2798..=2809).contains(&id) => {
                let n = (id - 2798) as usize + 1;
                let map = campaign::tutorial_path(&self.game_dir, n)?;
                return Some(SpAction::Launch(Launch {
                    map,
                    difficulty: 0,
                    slots: None,
                    tribes: Vec::new(),
                    start_resources: None,
                    mode: None,
                    views: Vec::new(),
                    changes: Changes::default(),
                }));
            }
            Sp::Briefing { campaign, mission } => {
                let camp = campaign::by_id(campaign)?;
                let b = brief_ids(camp.pack);
                if id == b.back {
                    self.open(list_screen(&camp));
                } else if id == b.ok {
                    let Some(map) = campaign::map_path(&self.game_dir, &camp.maps[mission]) else {
                        self.status = tr!("sp-map-missing", map = camp.maps[mission].as_str());
                        return None;
                    };
                    return Some(SpAction::Launch(Launch {
                        map,
                        difficulty: self.difficulty,
                        slots: None,
                        tribes: Vec::new(),
                        start_resources: None,
                        mode: None,
                        views: Vec::new(),
                        changes: Changes::default(),
                    }));
                } else if id == b.toggle {
                    self.tips = !self.tips;
                } else if id == b.up {
                    self.scroll = self.scroll.saturating_sub(1);
                } else if id == b.down {
                    self.scroll = (self.scroll + 1).min(self.story_lines);
                }
            }
            Sp::Load => match id {
                2340 => self.save_scroll = self.save_scroll.saturating_sub(1),
                2341 => {
                    self.save_scroll =
                        (self.save_scroll + 1).min(self.saves.len().saturating_sub(17));
                }
                2342 => {
                    let s = self.saves.get(self.save_sel?)?;
                    return Some(s.action());
                }
                2345..=2378 => {
                    let row = if id >= 2362 { id - 2362 } else { id - 2345 } as usize;
                    let i = self.save_scroll + row;
                    if i < self.saves.len() {
                        if self.save_sel == Some(i) {
                            // second click on the selected row loads it
                            return Some(self.saves[i].action());
                        }
                        self.save_sel = Some(i);
                    }
                }
                _ => {}
            },
            Sp::FreeMaps => return self.free_click(id),
            Sp::RandomMap => return self.random_click(id),
            Sp::GameSettings => return self.game_settings_click(id),
            Sp::FreeBriefing => match id {
                2055 => self.open(Sp::GameSettings),
                2056 => return self.free_launch().map(SpAction::Launch),
                2073 => self.tips = !self.tips,
                2070 => self.scroll = self.scroll.saturating_sub(1),
                2071 => self.scroll = (self.scroll + 1).min(self.story_lines),
                _ => {}
            },
            _ => {}
        }
        None
    }

    fn free_click(&mut self, id: u16) -> Option<SpAction> {
        let n = self
            .free
            .sel
            .and_then(|i| self.free.list.get(i).cloned())
            .map(|p| self.info(&p))
            .unwrap_or_default();
        let info = n.clone();
        let players = n.tribes.len().max(1);
        match id {
            2415 => {
                self.screen = None;
                self.open(Sp::LocalType);
            }
            2433 => self.open_game_settings(),
            2507 => self.open(Sp::RandomMap),
            2449..=2451 if (id - 2449) as u8 != self.free.cat => self.load_category((id - 2449) as u8),
            2431 => self.free.scroll = self.free.scroll.saturating_sub(1),
            2432 => {
                self.free.scroll =
                    (self.free.scroll + 1).min(self.free.list.len().saturating_sub(7))
            }
            2417..=2423 => {
                let i = self.free.scroll + (id - 2417) as usize;
                self.select_map(i);
            }
            2441 if info.u1() && info.u2() => {
                self.free.players = (self.free.players + 1).min(players)
            }
            2442 if info.u1() && info.u2() => {
                self.free.players = self.free.players.saturating_sub(1).max(2);
                self.free.teams = self.free.teams.min(self.free.players);
            }
            2445 if info.u1() => {
                let max = if self.free.mode == 3 { 2 } else { self.free.players };
                self.free.teams = (self.free.teams + 1).min(max)
            }
            2446 if info.u1() => {
                let min = if self.free.mode == 5 { 1 } else { 2 };
                self.free.teams = self.free.teams.saturating_sub(1).max(min)
            }
            2489 if info.u0() => self.free.resources = self.free.resources.saturating_sub(1).max(1),
            2490 if info.u0() => self.free.resources = (self.free.resources + 1).min(3),
            2487 | 2488 => {
                let m = info.modes();
                let cycle: Vec<u8> = [(1u8, m[0]), (2, m[1]), (3, m[2]), (5, m[3])]
                    .iter()
                    .filter(|x| x.1)
                    .map(|x| x.0)
                    .collect();
                if cycle.len() > 1 {
                    let i = cycle.iter().position(|&x| x == self.free.mode).unwrap_or(0);
                    let k = cycle.len();
                    let j = if id == 2488 { (i + 1) % k } else { (i + k - 1) % k };
                    self.set_mode(cycle[j], &info);
                }
            }
            2491 | 2492 if info.setups.len() > 1 => {
                let k = info.setups.len();
                self.free.setup = if id == 2492 { (self.free.setup + 1) % k } else { (self.free.setup + k - 1) % k };
                self.free.teams = info.setups[self.free.setup]
                    .1
                    .iter()
                    .max()
                    .map_or(1, |&t| t as usize + 1);
            }
            2475..=2480 => {
                let key = (id - 2475) as u8;
                if key == self.free.sort {
                    self.free.asc = !self.free.asc;
                } else {
                    self.free.sort = key;
                    self.free.asc = true;
                }
                self.sort_maps();
            }
            _ => {}
        }
        None
    }

    // ---- options ----

    /// Rows of the options screen: (label, value text, design y).
    fn option_rows(&self) -> Vec<(String, String)> {
        let s = crate::settings::get();
        let a = s.audio(crate::audio::Settings {
            master: 100,
            fx: 100,
            music: 100,
            user_mp3: false,
        });
        let lang = crate::settings::LANGUAGES
            .iter()
            .find(|l| l.0 == s.language)
            .map_or(format!("#{}", s.language), |l| l.1.to_string());
        let onoff = |b: bool| tr!(if b { "sp-on" } else { "sp-off" });
        vec![
            (tr!("sp-opt-language"), lang),
            (
                self.text_or("GUI_ACP_SND_SOUNDFX", "Sound effects"),
                format!("{} %", a.fx),
            ),
            (
                self.text_or("GUI_ACP_SND_MUSIC", "Music"),
                format!("{} %", a.music),
            ),
            (
                self.text_or("GUI_ACP_ETOOL_EXTEND", "Extended tooltips"),
                onoff(s.ext_tips),
            ),
            (
                self.text_or("GUI_ACP_ETOOL_SHOWMESSAGES", "Messages"),
                onoff(s.show_messages),
            ),
            (
                tr!("sp-opt-autosave"),
                if s.autosave_minutes == 0 {
                    tr!("sp-off")
                } else {
                    tr!("sp-minutes", count = s.autosave_minutes)
                },
            ),
        ]
    }

    const OPT_Y: f32 = 128.0;
    const OPT_ROW: f32 = 30.0;
    /// The button to the engine settings, under the original's options.
    const ENGINE_SETTINGS: [f32; 4] = [260.0, 128.0 + 6.0 * 30.0 + 14.0, 450.0, 30.0];

    /// Click on the options rows: `Some(None)` = handled.
    fn options_click(&mut self, x: f32, y: f32) -> Option<Option<SpAction>> {
        if inside(Self::ENGINE_SETTINGS, x, y) {
            self.screen = None;
            return Some(Some(SpAction::EngineSettings));
        }
        let rows = self.option_rows().len();
        for row in 0..rows {
            let ry = Self::OPT_Y + row as f32 * Self::OPT_ROW;
            let dir = if inside([480.0, ry, 30.0, 26.0], x, y) {
                -1
            } else if inside([670.0, ry, 30.0, 26.0], x, y) {
                1
            } else if inside([510.0, ry, 160.0, 26.0], x, y) {
                1
            } else {
                continue;
            };
            crate::settings::update(|s| match row {
                0 => {
                    let l = crate::settings::LANGUAGES;
                    let i = l.iter().position(|e| e.0 == s.language).unwrap_or(0) as i32;
                    s.language = l[(i + dir).rem_euclid(l.len() as i32) as usize].0;
                }
                1 => s.fx = Some((s.fx.unwrap_or(100) as i32 + 10 * dir).clamp(0, 100) as u8),
                2 => s.music = Some((s.music.unwrap_or(100) as i32 + 10 * dir).clamp(0, 100) as u8),
                3 => s.ext_tips = !s.ext_tips,
                4 => s.show_messages = !s.show_messages,
                _ => {
                    const STEPS: [u32; 6] = [0, 5, 10, 15, 30, 60];
                    let i = STEPS
                        .iter()
                        .position(|&v| v >= s.autosave_minutes)
                        .unwrap_or(2) as i32;
                    s.autosave_minutes = STEPS[(i + dir).rem_euclid(6) as usize];
                }
            });
            if row == 0 {
                // texts in the new language
                let (t, n) = crate::settings::load_texts(&self.game_dir);
                self.texts = t;
                self.names = n;
            }
            return Some(None);
        }
        let ok = self
            .container(Dat::Start, 20)?
            .controls
            .iter()
            .find(|k| k.id == 2510)
            .map(|k| [k.x as f32, k.y as f32, k.width as f32, k.height as f32])?;
        if inside(ok, x, y) {
            self.screen = None;
            return Some(Some(SpAction::Main));
        }
        None
    }

    // ---- drawing ----

    /// Hovered control and its tooltip.
    fn hover(&mut self) -> (Option<u16>, String) {
        let Some((dat, ci)) = self.place() else {
            return (None, String::new());
        };
        let Some(c) = self.container(dat, ci) else {
            return (None, String::new());
        };
        let st = self.states();
        let (x, y) = self.pointer;
        let id = hit(&c, &st, x, y);
        self.tutorial_hover = match (self.screen.as_ref(), id) {
            (Some(Sp::Tutorials), Some(i @ 2798..=2809)) => Some((i - 2798) as usize),
            (Some(Sp::Tutorials), _) => self.tutorial_hover,
            _ => None,
        };
        if let (Some(Sp::Table), Some(t)) = (self.screen.as_ref(), self.table()) {
            // pictures and numbers have a help, too
            let under = |k: &&Control| (f32::from(k.x)..f32::from(k.x + k.width)).contains(&x) && (f32::from(k.y)..f32::from(k.y + k.height)).contains(&y);
            let tip = c.controls.iter().rev().filter(under).filter(|k| st.get(&k.id).is_some_and(|s| !s.hidden)).find_map(|k| t.tip(&self.look, k.id));
            let tip = match tip {
                Some(Tip::Text(n)) => self.text_id(n),
                Some(Tip::Players(next)) => if next { tr!("players-next") } else { tr!("players-back") },
                Some(Tip::Good(g)) => crate::ui::good_text(g).map(|n| self.text(&n)).unwrap_or_default(),
                None => String::new(),
            };
            return (id, tip);
        }
        let tip = id
            .and_then(|i| c.controls.iter().find(|k| k.id == i))
            .map(|k| self.tip(k.tooltip))
            .unwrap_or_default();
        // free maps: the description of the hovered/selected map
        let tip = match (self.screen.as_ref(), id) {
            (Some(Sp::FreeMaps), Some(i @ 2417..=2423)) => self
                .free
                .list
                .get(self.free.scroll + (i - 2417) as usize)
                .cloned()
                .map(|p| self.info(&p).goal)
                .unwrap_or(tip),
            _ => tip,
        };
        (id, tip)
    }

    /// The 256×256 preview of a map in the atlas (one shared sprite).
    fn preview_sprite(&mut self, p: &mut Painter, map: &Path) -> Option<SpriteRef> {
        if let Some((s, cur)) = &self.preview {
            if cur == map {
                return Some(*s);
            }
        }
        let px = self.info(map).preview?;
        let s = match &self.preview {
            Some((s, _)) => {
                p.sprites.atlas.update(p.q, s, &px);
                *s
            }
            None => p.sprites.atlas.add(p.dev, p.q, 256, 256, &px, [0.0, 0.0]),
        };
        self.preview = Some((s, map.to_path_buf()));
        Some(s)
    }

    pub fn render(&mut self, p: &mut Painter) {
        let Some((dat, ci)) = self.place() else {
            return;
        };
        let Some(c) = self.container(dat, ci) else {
            p.line(
                &tr!("sp-file-missing", file = dat.file()),
                1,
                [60.0, 280.0, 680.0, 30.0],
                crate::text::Align::Center,
                true,
            );
            return;
        };
        let (hover, tip) = self.hover();
        p.hover = hover;
        let st = self.states();
        p.container(dat.set(), &c, &st);
        // previews and long texts
        match self.screen.clone() {
            Some(sc @ (Sp::FreeMaps | Sp::GameSettings | Sp::FreeBriefing)) => {
                if sc == Sp::FreeBriefing {
                    if let Some(k) = c.controls.iter().find(|k| k.id == 2057) {
                        let [_, _, body, _] = self.free_briefing_texts();
                        let r = [k.x as f32 + 2.0, k.y as f32, k.width as f32 - 4.0, k.height as f32];
                        let rows = Painter::rows(k.font, r[3]);
                        let n = p.text_fmt(&body, k.font, r, 0, self.scroll);
                        self.story_lines = n.saturating_sub(rows);
                        self.scroll = self.scroll.min(self.story_lines);
                    }
                }
                // map preview with numbered start positions
                let pid = match sc {
                    Sp::FreeMaps => 2495,
                    Sp::GameSettings => 2246,
                    _ => 2075,
                };
                let k = c.controls.iter().find(|k| k.id == pid).cloned();
                let cur = self.free.sel.and_then(|i| self.free.list.get(i)).cloned();
                if let (Some(k), Some(cur)) = (k, cur) {
                    let info = self.info(&cur);
                    if info.flags & 0x008 == 0 {
                        if let Some(s) = self.preview_sprite(p, &cur) {
                            p.preview(
                                &s,
                                [k.x as f32, k.y as f32, k.width as f32, k.height as f32],
                            );
                        }
                    }
                    let n = if self.free.players > 0 { self.free.players } else { info.tribes.len() };
                    let size = info.size.max(1) as f32;
                    for (i, &(sx, sy)) in info.starts.iter().take(n.min(8)).enumerate() {
                        let y = (sy as f32 * 160.0 / size).floor();
                        let x = (sx as f32 * 160.0 / size).floor() + ((160.0 - y) / 2.0).floor();
                        p.image(7, 52 + i as u16, k.x as f32 + x, k.y as f32 + y, [255; 4]);
                    }
                }
            }
            Some(Sp::RandomMap) => {
                let k = c.controls.iter().find(|k| k.id == 2022).cloned();
                if let (Some(k), Some(map)) = (k, self.rnd.preview.clone()) {
                    if let Some(s) = self.preview_sprite(p, &map) {
                        p.preview(&s, [k.x as f32, k.y as f32, k.width as f32, k.height as f32]);
                    }
                    let info = self.info(&map);
                    let size = info.size.max(1) as f32;
                    for (i, &(sx, sy)) in info.starts.iter().take(8).enumerate() {
                        let y = (sy as f32 * 160.0 / size).floor();
                        let x = (sx as f32 * 160.0 / size).floor() + ((160.0 - y) / 2.0).floor();
                        p.image(7, 52 + i as u16, k.x as f32 + x, k.y as f32 + y, [255; 4]);
                    }
                }
            }
            Some(Sp::Briefing { campaign, mission }) => {
                if let Some(camp) = campaign::by_id(campaign) {
                    let b = brief_ids(camp.pack);
                    if let Some(k) = c.controls.iter().find(|k| k.id == b.story) {
                        let story = self.text(&camp.story_name(mission));
                        let r = [
                            k.x as f32 + 2.0,
                            k.y as f32,
                            k.width as f32 - 4.0,
                            k.height as f32,
                        ];
                        let rows = Painter::rows(k.font, r[3]);
                        let n = p.text_fmt(&story, k.font, r, 0, self.scroll);
                        self.story_lines = n.saturating_sub(rows);
                        self.scroll = self.scroll.min(self.story_lines);
                    }
                    let map = campaign::map_path(&self.game_dir, &camp.maps[mission])
                        .filter(|_| !matches!(camp.pack, Pack::Base | Pack::AddOn | Pack::MissionCd));
                    let k = c.controls.iter().find(|k| k.id == b.preview).cloned();
                    if let (Some(map), Some(k)) = (map, k) {
                        if let Some(s) = self.preview_sprite(p, &map) {
                            p.preview(
                                &s,
                                [k.x as f32, k.y as f32, k.width as f32, k.height as f32],
                            );
                        }
                    }
                }
            }
            Some(Sp::Options) => {
                for (row, (label, value)) in self.option_rows().into_iter().enumerate() {
                    let y = Self::OPT_Y + row as f32 * Self::OPT_ROW;
                    p.rect([260.0, y - 1.0, 450.0, 28.0], [0, 0, 0, 120]);
                    p.line(
                        &label,
                        3,
                        [270.0, y, 210.0, 26.0],
                        crate::text::Align::Left,
                        true,
                    );
                    p.line(
                        "<",
                        1,
                        [480.0, y, 30.0, 26.0],
                        crate::text::Align::Center,
                        true,
                    );
                    p.line(
                        &value,
                        3,
                        [510.0, y, 160.0, 26.0],
                        crate::text::Align::Center,
                        true,
                    );
                    p.line(
                        ">",
                        1,
                        [670.0, y, 30.0, 26.0],
                        crate::text::Align::Center,
                        true,
                    );
                }
                let r = Self::ENGINE_SETTINGS;
                p.rect(r, [70, 55, 30, 230]);
                p.rect([r[0], r[1] + r[3] - 2.0, r[2], 2.0], [200, 160, 80, 200]);
                if inside(r, self.pointer.0, self.pointer.1) {
                    p.rect(r, [255, 240, 200, 40]);
                }
                p.line(&tr!("settings-open"), 3, r, crate::text::Align::Center, true);
            }
            Some(Sp::Result) => self.render_result(p, &c),
            Some(Sp::Table) => {
                for id in self.table().map(|t| t.rules(&self.look)).unwrap_or_default() {
                    if let Some(k) = c.controls.iter().find(|k| k.id == id) {
                        p.rect([f32::from(k.x) + 2.0, f32::from(k.y) + 15.0, f32::from(k.width) - 4.0, 2.0], [230, 230, 40, 255]);
                    }
                }
            }
            _ => {}
        }
        if self.screen == Some(Sp::GameSettings) {
            if let Some(a) = &self.account {
                a.draw(p);
            }
            if Self::split_offered() {
                let n = self.free.split.max(1);
                let mut rows = vec![if n == 1 { tr!("split-off") } else { tr!("split-n", n = n as u32) }];
                if n > 1 {
                    rows.push(if self.free.split_shared { tr!("split-shared") } else { tr!("split-own") });
                }
                for (r, t) in Self::SPLIT_ROWS.iter().zip(rows) {
                    p.rect([r[0], r[1] - 1.0, r[2], r[3] + 2.0], [0, 0, 0, 120]);
                    p.line(&t, 3, [r[0] + 8.0, r[1], r[2] - 16.0, r[3]], crate::text::Align::Left, true);
                }
            }
        }
        // notes and what a map is about: at the bottom, where the main menu
        // has its line
        let about = matches!((self.screen.as_ref(), hover), (Some(Sp::FreeMaps), Some(2417..=2423)));
        let line = if self.status.is_empty() && about { tip.clone() } else { self.status.clone() };
        if let Some(at) = self.label.spot().filter(|_| !about && !tip.is_empty()) {
            p.label(&tip, at);
            self.label.drawn();
        }
        if !line.is_empty() {
            let first = line.lines().next().unwrap_or("").to_string();
            p.rect([174.0, 578.0, 520.0, 22.0], [0, 0, 0, 150]);
            p.line(
                &first,
                12,
                [180.0, 580.0, 510.0, 20.0],
                crate::text::Align::Left,
                true,
            );
        }
    }

    fn render_result(&mut self, p: &mut Painter, c: &Container) {
        let Some(r) = self.result.clone() else { return };
        let area = c
            .controls
            .iter()
            .find(|k| k.id == 2560)
            .map_or([92.0, 94.0, 618.0, 442.0], |k| {
                [k.x as f32, k.y as f32, k.width as f32, k.height as f32]
            });
        let (x, w) = (area[0] + 60.0, area[2] - 120.0);
        let mut y = area[1] + 50.0;
        p.line(
            &r.title,
            17,
            [x, y, w, 34.0],
            crate::text::Align::Center,
            true,
        );
        y += 50.0;
        if let Some(m) = r
            .message
            .as_ref()
            .map(|n| self.text(n))
            .filter(|t| !t.is_empty())
        {
            p.text_fmt(&m, 3, [x, y, w, 90.0], 7, 0);
        }
        let next = if r.won
            && r.campaign
                .is_some_and(|(c, i)| campaign::by_id(c).is_some_and(|c| i + 1 < c.maps.len()))
        {
            tr!("sp-continue-next")
        } else {
            tr!("sp-continue")
        };
        p.line(
            &next,
            12,
            [x, area[1] + area[3] - 60.0, w, 24.0],
            crate::text::Align::Center,
            true,
        );
    }
}
