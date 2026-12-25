// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody has handed over, told by the files in it: a whole game,
//! graphics that stand in for those of a game, maps, or an add-on. The name of
//! the file or folder says nothing here.

use crate::facts::game_name;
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
}

impl Graphics {
    pub fn game(self) -> GameId {
        match self {
            Graphics::Hd => GameId::S4,
            Graphics::Ground => GameId::S2,
            Graphics::S3 => GameId::S3,
        }
    }

    pub fn of(game: &str) -> Option<Graphics> {
        [Graphics::Hd, Graphics::Ground, Graphics::S3].into_iter().find(|g| game_name(g.game()) == game)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// A whole game with its files.
    Game(GameId),
    Graphics(Graphics),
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

        assert_eq!(of(&["a/b.txt", "a/B.MAP"]), Some((What::Maps, "".into())));
        assert_eq!(of(&["X.wad/addon", "X.wad/a.wmf"]), Some((What::Maps, "".into())));
        assert_eq!(of(&["X.wad/addon", "X.wad/tribes/x.lua"]), Some((What::AddOn, "".into())));
        assert_eq!(of(&["1.zip", "2.7z"]), Some((What::Archives, "".into())));
        for nothing in [&["paks/readme.txt"][..], &["holiday.jpg", "letter.odt"], &[], &["mygfx/siedler3_xx.dat"], &["xtex5.lbm"]] {
            assert_eq!(of(nothing), None, "{nothing:?}");
        }
    }
}
