//! What the interface has to know about pictures, fonts and texts to lay
//! itself out: their sizes, but not their pixels. [`crate::art`] fills it from
//! the game's files; [`Look::plain`] is a stand-in without them.

use crate::{
    addons,
    kinds::{Building, Good, Job},
    spare,
    words::Language,
};
use std::collections::HashMap;
use wusel_formats_s2::{
    content::{self, Nation},
    text::encode_char,
};
use wusel_players::fingers::Symbol;

/// A picture the interface draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pic {
    /// One white pixel, to be stretched and coloured.
    White,
    /// Entry of [`wusel_formats_s2::content::IO_ARCHIVE`].
    Io(u16),
    Part(Part),
    /// Entry of the landscape's archive.
    Map(u16),
    /// Small picture of a building, for buttons.
    Icon(Nation, Building),
    /// The building as it stands on the map, and its shadow.
    House(Nation, Building),
    HouseShadow(Nation, Building),
    /// Entry of [`wusel_formats_s2::content::SHIP_ARCHIVE`].
    Ship(u16),
    /// A settler standing; `colored` are the parts in the player's colour.
    Person { nation: Nation, job: Job, colored: bool },
    /// Entry of the first game's archive.
    First(u16),
    /// The hollow of the round buttons in the first game's panel, with nothing in it.
    Hollow,
    /// What an addon brings; the game has no picture of it.
    Good(Good),
    Job(Job),
    /// Armour that is not to be delivered.
    NoArmor,
    /// On a button for fingers, our own drawing of this width.
    Symbol(Symbol, u16),
    /// A letter: its outline or its face.
    Letter { font: Font, sign: Sign, shade: Shade },
}

/// The parts and colours of a letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shade {
    /// The dark outline.
    Edge,
    /// The face, which takes any colour.
    Plain,
    /// The face in the colours of the game's windows: yellow above, golden below.
    Gold,
    /// The face as it is on parchment, dark above.
    Brown,
}

impl Shade {
    /// The colour of a part of a letter that is so bright in the game's font: 255 above, 232 in
    /// the middle and 184 below.
    fn color(self, bright: u8) -> [u8; 3] {
        let [above, middle, below] = match self {
            Shade::Edge | Shade::Plain => return [bright; 3],
            Shade::Gold => [[255, 255, 0], [255, 219, 20], [255, 190, 48]],
            Shade::Brown => [[89, 44, 16], [113, 69, 32], [138, 97, 52]],
        };
        let (from, to, part, all) = match bright {
            232.. => (middle, above, bright - 232, 23),
            _ => (below, middle, bright.saturating_sub(184), 48),
        };
        std::array::from_fn(|i| {
            let (from, to) = (from[i] as i32, to[i] as i32);
            (from + (to - from) * part as i32 / all) as u8
        })
    }

    pub(crate) fn paint(self, letter: &mut wusel_formats_s2::Image) {
        if matches!(self, Shade::Gold | Shade::Brown) {
            for p in letter.rgba.chunks_exact_mut(4) {
                let color = self.color(p[0]);
                p[..3].copy_from_slice(&color);
            }
        }
    }
}

/// Which letter, and from whose font.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Sign {
    /// Number in the game's font.
    Own(u8),
    /// The game's fonts lack it.
    Spare(char),
}

impl Pic {
    pub fn good(good: Good) -> Self {
        match good.own().filter(|g| !content::Good::EXTRA.contains(g)) {
            Some(own) => Self::Map(own.icon() as u16),
            None => Self::Good(good),
        }
    }

    /// As it lies at a flag and is carried.
    pub fn at_flag(good: Good) -> Self {
        good.own().map_or(Self::Good(good), |own| Self::Map(own.at_flag() as u16))
    }

    pub fn job(job: Job) -> Self {
        match job.own().filter(|j| !content::Job::EXTRA.contains(j)) {
            Some(own) => Self::Map(own.icon() as u16),
            None => Self::Job(job),
        }
    }

    pub fn io(n: usize) -> Self {
        Self::Io(n as u16)
    }
}

/// Parts of windows and of the screen's border, and the pointers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    Background,
    Title,
    TitleActive,
    TitleHeld,
    CornerLeft,
    CornerRight,
    Left,
    Right,
    Bottom,
    /// Covers the lower corners of a window.
    Knob,
    Close,
    CloseOver,
    CloseDown,
    Fold,
    FoldOver,
    FoldDown,
    /// The original has these pictures but no use for them.
    Pin,
    PinOver,
    PinDown,
    /// The bar with the four main buttons.
    Bar,
    Hand,
    HandDown,
    HandScroll,
    HandWait,
    /// While a road is built.
    HandRoad,
    /// Border of the screen: corners and the pieces repeated between them.
    ScreenTopLeft,
    ScreenTopRight,
    ScreenBottomLeft,
    ScreenBottomRight,
    ScreenTop,
    ScreenSide,
}

impl Part {
    pub const ALL: [Self; 31] = [
        Self::Background,
        Self::Title,
        Self::TitleActive,
        Self::TitleHeld,
        Self::CornerLeft,
        Self::CornerRight,
        Self::Left,
        Self::Right,
        Self::Bottom,
        Self::Knob,
        Self::Close,
        Self::CloseOver,
        Self::CloseDown,
        Self::Fold,
        Self::FoldOver,
        Self::FoldDown,
        Self::Pin,
        Self::PinOver,
        Self::PinDown,
        Self::Bar,
        Self::Hand,
        Self::HandDown,
        Self::HandScroll,
        Self::HandWait,
        Self::HandRoad,
        Self::ScreenTopLeft,
        Self::ScreenTopRight,
        Self::ScreenBottomLeft,
        Self::ScreenBottomRight,
        Self::ScreenTop,
        Self::ScreenSide,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Font {
    Small,
    Medium,
    Large,
}

/// Size of a picture and where in it its anchor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PicSize {
    pub w: i32,
    pub h: i32,
    pub ox: i32,
    pub oy: i32,
}

/// Texts of the game, by their numbers in the game's files.
#[derive(Debug, Clone, Default)]
pub struct Texts {
    /// `ONGAME`.
    pub game: Vec<Option<String>>,
    /// `NAMES`.
    pub names: Vec<Option<String>>,
    /// `KEYS`: the keyboard layout.
    pub keys: String,
    /// The file that came with the game.
    pub read_me: String,
    /// `HELPnnnn`.
    pub help: HashMap<u16, String>,
    /// Of what the files do not have.
    pub language: Language,
    /// Of what only this match has.
    pub others: Others,
}

/// Names of the buildings, goods and professions that only the match knows, by their numbers.
#[derive(Debug, Clone, Default)]
pub struct Others {
    pub buildings: Vec<Other>,
    pub goods: Vec<Other>,
    pub jobs: Vec<Other>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Other {
    pub name: String,
    /// The answer to "What is this?"; it can be empty.
    pub help: String,
}

impl Others {
    fn of(list: &[Other], n: u16) -> &str {
        list.get(usize::from(n)).map_or("", |o| &o.name)
    }
}

/// Position of a good, a building or a job in the game's list of names.
const GOODS: usize = 0;
const BUILDINGS: usize = 50;
const JOBS: usize = 120;

impl Texts {
    pub fn game(&self, n: usize) -> &str {
        self.game.get(n).and_then(|t| t.as_deref()).unwrap_or("")
    }

    pub fn name(&self, n: usize) -> &str {
        self.names.get(n).and_then(|t| t.as_deref()).unwrap_or("")
    }

    pub fn good(&self, good: impl Into<Good>) -> &str {
        match good.into() {
            Good::Own(g) => addons::good(g, self.language).unwrap_or_else(|| self.name(GOODS + good_name(g))),
            Good::Other(n) => Others::of(&self.others.goods, n),
        }
    }

    pub fn building(&self, b: impl Into<Building>) -> &str {
        match b.into() {
            Building::Own(b) => {
                addons::building(b, self.language).unwrap_or_else(|| self.name(BUILDINGS + building_name(b)))
            }
            Building::Other(n) => Others::of(&self.others.buildings, n),
        }
    }

    pub fn job(&self, job: impl Into<Job>) -> &str {
        match job.into() {
            Job::Own(j) => addons::job(j, self.language).unwrap_or_else(|| self.name(JOBS + job_name(j))),
            Job::Other(n) => Others::of(&self.others.jobs, n),
        }
    }

    pub fn donkey(&self) -> &str {
        self.name(JOBS + JOB_ORDER.len())
    }

    /// The text for "What is this?" about a building.
    pub fn building_help(&self, b: Building) -> Option<&str> {
        match b {
            Building::Own(b) => {
                addons::building_help(b, self.language).or_else(|| self.help(building_name(b) as u16))
            }
            Building::Other(n) => {
                self.others.buildings.get(usize::from(n)).map(|o| o.help.as_str()).filter(|h| !h.is_empty())
            }
        }
    }

    pub fn help(&self, n: u16) -> Option<&str> {
        self.help.get(&n).map(String::as_str)
    }
}

fn good_name(good: content::Good) -> usize {
    use content::Good::*;
    match good {
        Wood => 0,
        Boards => 1,
        Stones => 2,
        Ham => 3,
        Grain => 4,
        Flour => 5,
        Fish => 6,
        Meat => 7,
        Bread => 8,
        Water | WaterEmpty => 9,
        Beer => 10,
        Coal => 11,
        IronOre => 12,
        Gold => 13,
        Iron => 14,
        Coins => 15,
        Tongs => 16,
        Axe => 17,
        Saw => 18,
        PickAxe => 19,
        Hammer => 20,
        Shovel => 21,
        Crucible => 22,
        RodAndLine => 23,
        Scythe => 24,
        Cleaver => 25,
        RollingPin => 26,
        Bow => 27,
        Sword => 28,
        ShieldRomans | ShieldVikings | ShieldAfricans | ShieldJapanese => 29,
        Boat => 30,
        // Not in the game's list.
        Grapes | Wine | Skins | Leather | Armor => usize::MAX / 2,
    }
}

fn building_name(b: content::Building) -> usize {
    use content::Building::*;
    match b {
        Woodcutter => 0,
        Forester => 1,
        Quarry => 2,
        Fishery => 3,
        Hunter => 4,
        Sawmill => 5,
        Farm => 6,
        PigFarm => 7,
        DonkeyBreeding => 8,
        Slaughterhouse => 9,
        Mill => 10,
        Bakery => 11,
        IronSmelter => 12,
        Metalworks => 13,
        Armory => 14,
        Mint => 15,
        Shipyard => 16,
        Brewery => 17,
        GoldMine => 18,
        IronMine => 19,
        CoalMine => 20,
        GraniteMine => 21,
        Storehouse => 22,
        Harbor => 23,
        Headquarters => 24,
        Barracks => 25,
        Guardhouse => 26,
        Watchtower => 27,
        Fortress => 28,
        LookoutTower => 29,
        Well => 30,
        Catapult => 31,
        // Not in the game's list.
        Skinner | Vineyard | Winery | Temple | Tannery | LeatherWorks | Charburner => u16::MAX as usize,
    }
}

fn job_name(job: content::Job) -> usize {
    JOB_ORDER.iter().position(|j| *j == job).unwrap_or(0)
}

/// The order of the jobs' names in the game's files.
const JOB_ORDER: [content::Job; 29] = [
    content::Job::Helper,
    content::Job::Woodcutter,
    content::Job::Fisher,
    content::Job::Forester,
    content::Job::Carpenter,
    content::Job::Stonemason,
    content::Job::Hunter,
    content::Job::Farmer,
    content::Job::Miller,
    content::Job::Baker,
    content::Job::Butcher,
    content::Job::Miner,
    content::Job::Brewer,
    content::Job::PigBreeder,
    content::Job::DonkeyBreeder,
    content::Job::IronFounder,
    content::Job::Minter,
    content::Job::Metalworker,
    content::Job::Armorer,
    content::Job::Builder,
    content::Job::Planer,
    content::Job::Geologist,
    content::Job::Private,
    content::Job::PrivateFirstClass,
    content::Job::Sergeant,
    content::Job::Officer,
    content::Job::General,
    content::Job::Scout,
    content::Job::Shipwright,
];

#[derive(Debug, Clone)]
pub struct Look {
    pub sizes: HashMap<Pic, PicSize>,
    /// Width of every letter by its code page 437 number; 0: not there.
    pub widths: [[u8; 256]; 3],
    /// Height of the letters.
    pub heights: [i32; 3],
    pub texts: Texts,
    pub language: Language,
    /// Only with the first game's interface: its texts.
    pub first: Option<FirstTexts>,
}

/// The texts of the first game by their names. All of them are short lines in capitals.
#[derive(Debug, Clone, Default)]
pub struct FirstTexts(pub std::collections::BTreeMap<String, String>);

impl FirstTexts {
    /// One of the numbered lines of its windows.
    pub fn line(&self, n: u16) -> &str {
        self.raw_line(n).trim()
    }

    /// The same with the blanks it begins with, which put it in its place.
    pub fn raw_line(&self, n: u16) -> &str {
        self.0.get(&format!("STATTEXT{n}")).map_or("", |t| t.trim_end())
    }
}

impl Look {
    /// Sizes close to the game's, and numbers in place of its texts. For tests
    /// without the game's files.
    pub fn plain() -> Self {
        let width = |n: usize| {
            std::array::from_fn(|c| match c as u8 {
                0..32 => 0,
                b' ' => 4 + n as u8,
                b'i' | b'l' | b'!' | b'.' | b',' | b':' | b'\'' | b'I' => 4 + n as u8,
                b'm' | b'w' | b'M' | b'W' => 9 + 2 * n as u8,
                _ => 6 + 2 * n as u8,
            })
        };
        let text = |list: &str, n: usize| Some(format!("{list} {n}"));
        let others = |what: &str| {
            (0..100).map(|n| Other { name: format!("{what} {n}"), help: "Some help. ".repeat(20) }).collect()
        };
        Self {
            sizes: HashMap::new(),
            widths: [width(0), width(1), width(2)],
            heights: [9, 11, 14],
            texts: Texts {
                game: (0..600).map(|n| text("Text", n)).collect(),
                names: (0..300).map(|n| text("Name", n)).collect(),
                keys: "Keys\n".repeat(40),
                read_me: "Read me.\n".repeat(60),
                help: (0..32).chain(1000..1011).map(|n| (n, "Some help. ".repeat(30))).collect(),
                language: Language::English,
                others: Others {
                    buildings: others("House"),
                    goods: others("Good"),
                    jobs: others("Job"),
                },
            },
            language: Language::English,
            first: None,
        }
    }

    /// Pictures that are not known count as 32 x 32.
    pub fn size(&self, pic: Pic) -> PicSize {
        match pic {
            Pic::White => PicSize { w: 1, h: 1, ox: 0, oy: 0 },
            Pic::Symbol(_, side) => PicSize { w: side.into(), h: side.into(), ox: 0, oy: 0 },
            Pic::Letter { font, sign: Sign::Spare(c), .. } => spare::size(font, c, self.heights[font as usize]),
            Pic::Letter { font, sign: Sign::Own(code), .. } => PicSize {
                w: self.widths[font as usize][code as usize] as i32,
                h: self.heights[font as usize],
                ox: 0,
                oy: 0,
            },
            _ => self.sizes.get(&pic).copied().unwrap_or(match pic {
                Pic::Part(p) => part_size(p),
                // The scroll, on which other things are placed.
                Pic::Io(228) => PicSize { w: 230, h: 162, ox: 115, oy: 81 },
                _ => PicSize { w: 32, h: 32, ox: 16, oy: 16 },
            }),
        }
    }

    pub fn height(&self, font: Font) -> i32 {
        self.heights[font as usize]
    }

    /// The letter drawn for `c`, and its width.
    pub fn letter(&self, font: Font, c: char) -> (Sign, i32) {
        let widths = &self.widths[font as usize];
        let own = |c| {
            let code = encode_char(c).filter(|n| widths[*n as usize] > 0)?;
            Some((Sign::Own(code), widths[code as usize] as i32))
        };
        own(c)
            .or_else(|| own(spare::plain(c)?))
            .or_else(|| Some((Sign::Spare(c), spare::width(font, c)?)))
            .or_else(|| own('?'))
            .unwrap_or((Sign::Own(b'?'), 0))
    }

    pub fn width(&self, font: Font, text: &str) -> i32 {
        text.chars().map(|c| self.letter(font, c).1).sum()
    }

    /// `text` as far as it fits into `width`, with dots if something is
    /// missing.
    pub fn shorten(&self, font: Font, text: &str, width: i32) -> String {
        if self.width(font, text) <= width {
            return text.to_string();
        }
        let room = width - self.width(font, "...");
        let mut out = String::new();
        let mut used = 0;
        for c in text.chars() {
            used += self.letter(font, c).1;
            if used > room {
                break;
            }
            out.push(c);
        }
        out.truncate(out.trim_end().len());
        out + "..."
    }

    /// Breaks `text` into lines of at most `width`. A word that is too long
    /// for a line is cut.
    pub fn wrap(&self, font: Font, text: &str, width: i32) -> Vec<String> {
        let mut lines = Vec::new();
        for part in text.split('\n') {
            let mut line = String::new();
            let mut used = 0;
            for word in part.split(' ') {
                let space = if line.is_empty() { 0 } else { self.letter(font, ' ').1 };
                let mut wide = self.width(font, word);
                if used + space + wide > width && !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                    used = 0;
                }
                let mut word = word.to_string();
                while wide > width && word.chars().count() > 1 {
                    let mut cut = 0;
                    let mut w = 0;
                    for (i, c) in word.char_indices() {
                        w += self.letter(font, c).1;
                        if w > width && i > 0 {
                            break;
                        }
                        cut = i + c.len_utf8();
                    }
                    lines.push(word[..cut].to_string());
                    word.drain(..cut);
                    wide = self.width(font, &word);
                }
                if !line.is_empty() {
                    line.push(' ');
                    used += space;
                }
                line.push_str(&word);
                used += wide;
            }
            lines.push(line);
        }
        lines
    }
}

fn part_size(p: Part) -> PicSize {
    let (w, h) = match p {
        Part::Background => (32, 32),
        Part::Title | Part::TitleActive | Part::TitleHeld => (64, 20),
        Part::CornerLeft => (35, 20),
        Part::CornerRight => (34, 20),
        Part::Left | Part::Right => (10, 64),
        Part::Bottom => (64, 11),
        Part::Knob
        | Part::Close
        | Part::CloseOver
        | Part::CloseDown
        | Part::Fold
        | Part::FoldOver
        | Part::FoldDown
        | Part::Pin
        | Part::PinOver
        | Part::PinDown => (16, 16),
        Part::Bar => (236, 40),
        Part::Hand | Part::HandDown | Part::HandWait => (32, 32),
        Part::HandScroll => (30, 21),
        Part::HandRoad => (20, 14),
        Part::ScreenTopLeft | Part::ScreenTopRight => (48, 94),
        Part::ScreenBottomLeft | Part::ScreenBottomRight => (94, 114),
        Part::ScreenTop => (450, 12),
        Part::ScreenSide => (12, 271),
    };
    PicSize { w, h, ox: 0, oy: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_lines() {
        let l = Look::plain();
        let lines = l.wrap(Font::Medium, "one two three\nfour  fivefivefivefivefive", 60);
        assert!(lines.iter().all(|s| l.width(Font::Medium, s) <= 60), "{lines:?}");
        assert_eq!(lines.concat().replace(' ', ""), "onetwothreefourfivefivefivefivefive");
        assert_eq!(l.wrap(Font::Small, "", 50), [""]);
        // Narrower than any letter: still ends.
        assert_eq!(l.wrap(Font::Small, "abc", 1).len(), 3);
        let s = l.shorten(Font::Medium, "a rather long text", 70);
        assert!(s.ends_with("...") && l.width(Font::Medium, &s) <= 70);
    }

    #[test]
    fn letters_the_game_lacks() {
        let l = Look::plain();
        assert_eq!(l.letter(Font::Medium, '—'), l.letter(Font::Medium, '-'));
        for font in [Font::Small, Font::Medium, Font::Large] {
            for c in "Жłя人口".chars() {
                let (sign, w) = l.letter(font, c);
                assert!(sign == Sign::Spare(c) && w >= 3, "{c}");
                let size = l.size(Pic::Letter { font, sign, shade: Shade::Plain });
                let (face, edge) = (spare::image(font, c, l.height(font), true), spare::image(font, c, l.height(font), false));
                let ink = |i: &wusel_formats_s2::Image| i.rgba.iter().skip(3).step_by(4).map(|a| *a as u32).sum::<u32>();
                let (face, edge) = (face.unwrap(), edge.unwrap());
                assert_eq!((face.width as i32, face.height as i32), (size.w, size.h));
                assert!(ink(&face) > 500 && ink(&edge) > ink(&face), "{c}");
            }
        }
        assert_eq!(l.letter(Font::Small, '\u{e000}').0, Sign::Own(b'?'));
    }

    #[test]
    fn names() {
        for (list, base) in [(&content::Building::ALL.map(building_name)[..], 32), (&content::Job::ALL.map(job_name)[..], 29)] {
            let mut seen = vec![false; base];
            list.iter().for_each(|n| seen[*n] = true);
            assert!(seen.iter().all(|s| *s));
        }
        assert_eq!(good_name(content::Good::Boat), 30);
    }
}
