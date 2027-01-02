// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody has handed over, told by the files in it: a whole game,
//! graphics or music that stand in for those of a game, maps, or an add-on. The name of
//! the file or folder says nothing here.

use crate::facts::game_name;
use crate::kept;
use crate::known::Known;
use crate::unpack::{MAP_ENDINGS, has_ending};
use std::path::Path;
use wusel_match::GameId;

/// Pictures that are drawn in place of a game's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Graphics {
    /// The Settlers IV in high resolution: `paks/20/20-0.dds`.
    Hd,
    /// Ground of The Settlers II: `TEX5.LBM`.
    Ground,
    /// Files of The Settlers III: `siedler3_00.f8007e01f.dat`.
    S3,
    /// The Settlers II 10th Anniversary, of which the view in 3D takes people, houses and wares:
    /// `settings/buildings.xml`.
    Tenth,
    /// Trees, stones and ground for the view in 3D: `things/fir.glb` and `ground/`.
    Nature,
    /// Our own people for the tribes of III and IV when games are mixed: `people/` and `number.txt`.
    Drawings,
}

impl Graphics {
    pub fn game(self) -> GameId {
        match self {
            Graphics::Hd => GameId::S4,
            Graphics::Ground | Graphics::Tenth | Graphics::Nature => GameId::S2,
            Graphics::S3 | Graphics::Drawings => GameId::S3,
        }
    }

    const ALL: [Graphics; 6] = [Graphics::Hd, Graphics::Ground, Graphics::S3, Graphics::Tenth, Graphics::Nature, Graphics::Drawings];

    /// As the library writes it down.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Graphics::Hd | Graphics::Ground | Graphics::S3 => kept::GRAPHICS,
            Graphics::Tenth => kept::MODELS,
            Graphics::Nature => kept::NATURE,
            Graphics::Drawings => kept::DRAWINGS,
        }
    }

    /// What was written down with this word for this game.
    pub(crate) fn of(word: &str, game: &str) -> Option<Graphics> {
        Self::ALL.into_iter().find(|g| g.word() == word && game_name(g.game()) == game)
    }

    /// Where all of this kind is from, if there is only one such place.
    pub(crate) fn source(self) -> Option<&'static str> {
        match self {
            Graphics::Hd | Graphics::Ground | Graphics::S3 => None,
            Graphics::Tenth => Some("s2-10th"),
            Graphics::Nature => Some("own-models"),
            Graphics::Drawings => Some("mixed-drawings"),
        }
    }

    /// Can it be from there?
    pub(crate) fn fits(self, source: &Known) -> bool {
        match self.source() {
            Some(only) => source.id == only,
            None => source.games.iter().any(|g| g == game_name(self.game())) && Self::ALL.iter().all(|g| g.source() != Some(&source.id)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A whole game with its files.
    Game(GameId),
    Graphics(Graphics),
    /// Recordings for The Settlers II: the image of its CD, or files in a folder.
    Music,
    /// A SoundFont: instruments for the games whose music is notes.
    Instruments,
    /// Maps of any game, also a campaign.
    Maps,
    /// An add-on for Widelands without maps, which we cannot use yet.
    AddOn,
    /// Nothing but archives; each has to be looked at by itself.
    Archives,
}

/// Something and the folder it lies in: empty, or with `/` at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub what: What,
    pub at: String,
}

/// `files`: paths with `/`, in any case.
pub fn look<S: AsRef<str>>(files: &[S]) -> Option<Seen> {
    let low: Vec<String> = files.iter().map(|f| f.as_ref().to_ascii_lowercase()).collect();
    let seen = |what, at: &str| Some(Seen { what, at: at.to_string() });
    // the shortest place first: a copy in a folder with old things is not the game
    let places = |end: &dyn Fn(&str) -> Option<usize>| {
        let mut all: Vec<&str> = low.iter().filter_map(|f| end(f).map(|n| &f[..n])).filter(|p| p.is_empty() || p.ends_with('/')).collect();
        all.sort_by_key(|p| (p.len(), *p));
        all.dedup();
        all
    };
    let has = |start: &str| low.iter().any(|f| f.starts_with(start));
    // in its original writing
    let own = |low_place: &str| {
        let i = low.iter().position(|f| f.starts_with(low_place)).unwrap_or(0);
        files.get(i).and_then(|f| f.as_ref().get(..low_place.len())).unwrap_or(low_place).to_string()
    };
    let game = |g: GameId, at: &str| Some(Seen { what: What::Game(g), at: own(at) });

    for at in places(&|f| f.strip_suffix("data/map_0_z.lst").map(str::len)) {
        if has(&format!("{at}gfx/palette/")) {
            return game(GameId::S2, at);
        }
    }
    let part = |f: &str, middle: &str| f.match_indices(middle).map(|(i, _)| i).find(|i| *i == 0 || f[..*i].ends_with('/'));
    for at in places(&|f| part(f, "gfx/siedler3_")) {
        if has(&format!("{at}map/")) {
            return game(GameId::S3, at);
        }
    }
    for at in places(&|f| part(f, "gfx/").filter(|i| f.ends_with(".gfx") && !f[i + 4..].contains('/')).or_else(|| f.strip_suffix("gfx.lib").map(str::len))) {
        if has(&format!("{at}map/")) {
            return game(GameId::S4, at);
        }
    }
    for at in places(&|f| part(f, "tribes/initialization/")) {
        if has(&format!("{at}world/")) && has(&format!("{at}scripting/")) {
            return game(GameId::Wl, at);
        }
    }
    let s1 = |f: &str| ["spad.pa", "spae.pa", "spaf.pa"].iter().find_map(|n| f.strip_suffix(n)).map(|p| p.strip_suffix("loca/").unwrap_or(p).len());
    if let Some(at) = places(&s1).first() {
        return game(GameId::S1, at);
    }
    for at in places(&|f| f.strip_suffix("settings/buildings.xml").map(str::len)) {
        if has(&format!("{at}character/")) && has(&format!("{at}buildings/")) {
            return seen(What::Graphics(Graphics::Tenth), &own(at));
        }
    }
    for at in places(&|f| part(f, "things/").filter(|i| f.ends_with(".glb") && !f[i + 7..].contains('/'))) {
        if has(&format!("{at}ground/")) {
            return seen(What::Graphics(Graphics::Nature), &own(at));
        }
    }
    for at in places(&|f| f.strip_suffix("number.txt").map(str::len)) {
        if has(&format!("{at}people/s3-")) && has(&format!("{at}people/s4-")) {
            return seen(What::Graphics(Graphics::Drawings), &own(at));
        }
    }

    let sheets = |f: &str| {
        ["paks/", "paks-lite/"].iter().find_map(|p| part(f, p).filter(|i| {
            let rest = &f[i + p.len()..];
            rest.starts_with(|c: char| c.is_ascii_digit()) && (rest.ends_with(".dds") || rest.ends_with(".pak"))
        }))
    };
    if let Some(at) = places(&sheets).first() {
        return seen(What::Graphics(Graphics::Hd), &own(at));
    }
    if low.iter().any(|f| has_ending(f, &MAP_ENDINGS)) {
        return seen(What::Maps, "");
    }
    let name = |f: &str| f.rsplit('/').next().unwrap_or("").to_string();
    if low.iter().any(|f| is_s3_graphics(&name(f))) {
        return seen(What::Graphics(Graphics::S3), "");
    }
    if low.iter().any(|f| is_ground(&name(f))) {
        return seen(What::Graphics(Graphics::Ground), "");
    }
    if low.iter().any(|f| f.ends_with(".wad/addon") || f == "addon") {
        return seen(What::AddOn, "");
    }
    let place = |f: &String| f.rfind('/').map_or(0, |i| i + 1);
    let mut sheets = low.iter().filter(|f| is_sheet(f));
    let image = |at: &str| low.iter().any(|f| f.starts_with(at) && place(f) == at.len() && is_image(f));
    if let Some(at) = sheets.find_map(|f| Some(&f[..place(f)]).filter(|at| image(at))) {
        return seen(What::Music, &own(at));
    }
    // (a SoundFont often has a piece with it, to show how it sounds)
    if let Some(f) = low.iter().filter(|f| is_font(f)).min_by_key(|f| place(f)) {
        return seen(What::Instruments, &own(&f[..place(f)]));
    }
    // the folder with the most of them; of equal ones the first
    let mut discs: Vec<(usize, &str)> = Vec::new();
    for at in low.iter().filter(|f| has_ending(f, &RECORDINGS)).map(|f| &f[..place(f)]) {
        match discs.iter_mut().find(|d| d.1 == at) {
            Some(d) => d.0 += 1,
            None => discs.push((1, at)),
        }
    }
    if let Some((_, at)) = discs.into_iter().rev().max_by_key(|d| d.0) {
        return seen(What::Music, &own(at));
    }
    if low.iter().any(|f| has_ending(f, &["zip", "7z"])) {
        return seen(What::Archives, "");
    }
    None
}

/// `siedler3_08.f8007e01f.dat`; lower case.
pub fn is_s3_graphics(name: &str) -> bool {
    name.strip_prefix("siedler3_").is_some_and(|r| r.ends_with(".dat") && r.as_bytes().get(..2).is_some_and(|n| n.iter().all(u8::is_ascii_digit)))
}

/// `tex5.lbm`; lower case.
pub fn is_ground(name: &str) -> bool {
    matches!(name, "tex5.lbm" | "tex6.lbm" | "tex7.lbm")
}

/// What `wusel_sound` can play from a file.
const RECORDINGS: [&str; 2] = ["mp3", "ogg"];

/// Says where the tracks of a CD are in its image; lower case or not.
pub fn is_sheet(name: &str) -> bool {
    has_ending(name, &["ins", "cue"])
}

fn is_image(name: &str) -> bool {
    has_ending(name, &["gog", "bin", "img"])
}

/// One of the files of a CD.
pub fn is_disc(name: &str) -> bool {
    is_sheet(name) || is_image(name)
}

/// A SoundFont that `wusel_sound` can read.
pub fn is_font(name: &str) -> bool {
    has_ending(name, &["sf2", "sf3"]) && !name.rsplit('/').next().unwrap_or(name).starts_with("._")
}

/// A file of music, or of a CD with music.
pub fn is_music(name: &str) -> bool {
    is_disc(name) || has_ending(name, &RECORDINGS)
}

/// More files than this are not looked at: it is somebody's whole disk.
const MAX_FILES: usize = 150_000;
const MAX_DEPTH: usize = 10;

/// All files below a folder with `/`, those in it first; links are not
/// followed out of it. `ends` (lower case): only these; empty: all.
pub fn files_in(folder: &Path, ends: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut open = std::collections::VecDeque::from([(folder.to_path_buf(), String::new(), 0)]);
    let mut looked = 0;
    while let Some((at, before, depth)) = open.pop_front() {
        let mut list: Vec<_> = std::fs::read_dir(&at).into_iter().flatten().flatten().collect();
        list.sort_by_key(|e| e.file_name());
        for e in list {
            looked += 1;
            if looked > MAX_FILES {
                return out;
            }
            // (names that are no text cannot be written down)
            let (Ok(kind), Some(name)) = (e.file_type(), e.file_name().to_str().map(|n| format!("{before}{n}"))) else { continue };
            if kind.is_dir() && depth < MAX_DEPTH && !e.file_name().to_string_lossy().starts_with('.') {
                open.push_back((e.path(), name + "/", depth + 1));
            } else if kind.is_file() && (ends.is_empty() || has_ending(&name, ends)) {
                out.push(name);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_by_its_files() {
        let of = |files: &[&str]| look(files).map(|s| (s.what, s.at));
        let game = |g, at: &str| Some((What::Game(g), at.to_string()));
        assert_eq!(of(&["Old/S2/DATA/MAP_0_Z.LST", "Old/S2/GFX/PALETTE/PAL5.BBM", "Old/S2/WORLDS/x.SWD"]), game(GameId::S2, "Old/S2/"));
        assert_eq!(of(&["GFX/Siedler3_00.f8007e01f.dat", "Map/x.map"]), game(GameId::S3, ""));
        assert_eq!(of(&["S4/Gfx/2.gfx", "S4/Map/User/x.map", "S4/Plugins/HDPatch/paks/2/2-0.dds"]), game(GameId::S4, "S4/"));
        assert_eq!(of(&["S4/gfx.lib", "S4/Map/x.map"]), game(GameId::S4, "S4/"));
        assert_eq!(of(&["S1/loca/SPAE.PA"]), game(GameId::S1, "S1/"));
        assert_eq!(of(&["SPAD.PA"]), game(GameId::S1, ""));
        assert_eq!(of(&["w/data/tribes/initialization/a/init.lua", "w/data/world/init.lua", "w/data/scripting/x.lua"]), game(GameId::Wl, "w/data/"));

        let graphics = |g, at: &str| Some((What::Graphics(g), at.to_string()));
        assert_eq!(of(&["Plugins/HDPatch/paks/20/20-0.dds", "Plugins/HDPatch/gfx/20.gfx"]), graphics(Graphics::Hd, "Plugins/HDPatch/"));
        assert_eq!(of(&["paks-lite/2#SnowOrig.pak"]), graphics(Graphics::Hd, ""));
        assert_eq!(of(&["Winter/siedler3_00.f8007e01f.dat", "readme.txt"]), graphics(Graphics::S3, ""));
        assert_eq!(of(&["TEX_RUSTY/TEX5.LBM"]), graphics(Graphics::Ground, ""));
        // (with maps of its own, which are not for any game we play)
        let tenth = ["Tenth/data/buildings/bakery.xml", "Tenth/data/Character/x.xml", "Tenth/data/map/a.map", "Tenth/data/Settings/Buildings.xml", "Tenth/unins000.exe"];
        assert_eq!(of(&tenth), graphics(Graphics::Tenth, "Tenth/data/"));
        assert_eq!(of(&["pack/things/fir.glb", "pack/ground/snow_02.colour.webp", "pack/COPYING"]), graphics(Graphics::Nature, "pack/"));
        assert_eq!(of(&["pack/people/s3-roman/hunter-walk.png", "pack/people/s4-roman/scout-walk.png", "pack/number.txt"]), graphics(Graphics::Drawings, "pack/"));

        assert_eq!(of(&["a/b.txt", "a/B.MAP"]), Some((What::Maps, "".into())));
        assert_eq!(of(&["X.wad/addon", "X.wad/a.wmf"]), Some((What::Maps, "".into())));
        assert_eq!(of(&["X.wad/addon", "X.wad/tribes/x.lua"]), Some((What::AddOn, "".into())));
        assert_eq!(of(&["1.zip", "2.7z"]), Some((What::Archives, "".into())));
        let music = |at: &str| Some((What::Music, at.to_string()));
        assert_eq!(of(&["SETTLERS2.gog", "SETTLERS2.ins"]), music(""));
        assert_eq!(of(&["Discs/S2/CD.cue", "Discs/S2/cd.BIN", "Discs/a.mp3"]), music("Discs/S2/"));
        assert_eq!(of(&["cover.jpg", "Rip/02.mp3", "Rip/03.MP3", "x/1.ogg"]), music("Rip/"));
        assert_eq!(of(&["demo.mp3", "GM/Big.SF2", "GM/readme.txt"]), Some((What::Instruments, "GM/".into())));
        assert_eq!(of(&["a/b.map", "a/1.mp3"]), Some((What::Maps, "".into())));
        for nothing in [&["cd.cue", "other/cd.bin"][..], &["SETTLERS2.gog"], &["paks/readme.txt"], &["holiday.jpg", "letter.odt"], &[], &["mygfx/siedler3_xx.dat"], &["xtex5.lbm"], &["settings/buildings.xml"], &["things/fir.glb"]] {
            assert_eq!(of(nothing), None, "{nothing:?}");
        }
    }
}
