//! Campaigns of the base game and the add-ons: which map belongs to which
//! campaign and mission, the text names of their titles and briefings, and
//! the player's progress (won missions) under the user directory.
//!
//! The grouping follows the shipped data: maps in `Map/Campaign` are named
//! per campaign (`roman01`, `AO_trojan05`, `MCD2_viking3`, …) and the texts
//! follow `<PREFIX>_TITLE_NN`, `…_BRIEFING_NN`, `…_STORY_NN`, `…_TIPS_NN`.
//! The map ↔ text prefix pairs of the Mission CD were matched by the text
//! names the mission scripts use (e.g. `MD_` shows `MD_CONQUER_SCRIPT_*`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Which start-screen set a campaign's menus come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pack {
    /// Base game (`GUISetStartscreens.DAT`).
    Base,
    /// The Trojans and the Elixir of Power (`GUISetAOStartscreens.DAT`).
    AddOn,
    /// Mission CD (`GUISetMDStartscreens.DAT`).
    MissionCd,
    /// The New World / Mission CD 2 (`GUISetMD2Startscreens.DAT`).
    NewWorld,
    /// Great Campaigns / Community Pack (`GUISetXMD3Startscreens.DAT`).
    Great,
}

pub struct Campaign {
    pub id: &'static str,
    pub pack: Pack,
    /// Text name of the campaign's caption.
    pub caption: &'static str,
    /// Map file stems of the missions, in order.
    pub maps: Vec<String>,
    /// Text name prefixes: titles, briefings, stories, tips.
    title: &'static str,
    briefing: &'static str,
    story: &'static str,
    tips: &'static str,
}

impl Campaign {
    fn text(prefix: &str, i: usize) -> String {
        format!("{prefix}_{:02}", i + 1)
    }
    pub fn title_name(&self, i: usize) -> String {
        Self::text(self.title, i)
    }
    pub fn briefing_name(&self, i: usize) -> String {
        Self::text(self.briefing, i)
    }
    pub fn story_name(&self, i: usize) -> String {
        Self::text(self.story, i)
    }
    pub fn tips_name(&self, i: usize) -> String {
        Self::text(self.tips, i)
    }
}

#[allow(clippy::too_many_arguments)]
fn camp(
    id: &'static str,
    pack: Pack,
    caption: &'static str,
    maps: Vec<String>,
    title: &'static str,
    briefing: &'static str,
    story: &'static str,
    tips: &'static str,
) -> Campaign {
    Campaign {
        id,
        pack,
        caption,
        maps,
        title,
        briefing,
        story,
        tips,
    }
}

fn numbered(stem: &str, n: usize, two_digits: bool) -> Vec<String> {
    (1..=n)
        .map(|i| {
            if two_digits {
                format!("{stem}{i:02}")
            } else {
                format!("{stem}{i}")
            }
        })
        .collect()
}

/// All campaigns, in menu order.
pub fn all() -> Vec<Campaign> {
    use Pack::*;
    let mut v = vec![
        camp(
            "roman",
            Base,
            "GUI_CAPTION_MENU_CAMPAIGN_ROMAN_1ST",
            numbered("roman", 3, true),
            "ROMANS_TITLE",
            "ROMANS_BRIEFING",
            "ROMANS_STORY",
            "ROMANS_TIPS",
        ),
        camp(
            "viking",
            Base,
            "GUI_CAPTION_MENU_CAMPAIGN_VIKING_1ST",
            numbered("viking", 3, true),
            "VIKINGS_TITLE",
            "VIKINGS_BRIEFING",
            "VIKINGS_STORY",
            "VIKINGS_TIPS",
        ),
        camp(
            "maya",
            Base,
            "GUI_CAPTION_MENU_CAMPAIGN_MAYA_1ST",
            numbered("maya", 3, true),
            "MAYANS_TITLE",
            "MAYANS_BRIEFING",
            "MAYANS_STORY",
            "MAYANS_TIPS",
        ),
        camp(
            "dark",
            Base,
            "GUI_S_LT_DARKTRIBE_TT",
            numbered("dark", 12, true),
            "DARK_TITLE",
            "DARKTR_BRIEFING",
            "DARKTRIBE_STORY",
            "DARKTRIBE_TIPS",
        ),
    ];
    for (id, cap, stem, n, two, pre) in [
        (
            "ao_roman",
            "AO_CAPTION_ROMAN_MENU",
            "AO_roman",
            4,
            false,
            "AO_ROMAN",
        ),
        (
            "ao_viking",
            "AO_CAPTION_VIKING_MENU",
            "AO_Viking",
            4,
            false,
            "AO_VIKING",
        ),
        (
            "ao_maya",
            "AO_CAPTION_MAYAN_MENU",
            "AO_maya",
            4,
            false,
            "AO_MAYAN",
        ),
        (
            "ao_settle",
            "AO_CAPTION_SETTLE_MENU",
            "AO_settle",
            4,
            false,
            "AO_SETTLE",
        ),
        (
            "ao_trojan",
            "AO_CAPTION_TROJAN_MENU",
            "AO_trojan",
            12,
            true,
            "AO_TROJAN",
        ),
    ] {
        v.push(prefixed(id, AddOn, cap, numbered(stem, n, two), pre));
    }
    for (id, cap, stem, n, pre) in [
        ("md_dark", "MD_CAPTION_DARK_MENU", "MD_roman", 5, "MD_DARK"),
        (
            "md_historical",
            "MD_CAPTION_HISTORICAL_MENU",
            "MD_maya",
            5,
            "MD_HISTORICAL",
        ),
        (
            "md_conquer",
            "MD_CAPTION_CONQUER_MENU",
            "MD_viking",
            5,
            "MD_CONQUER",
        ),
        (
            "md_eco",
            "MD_CAPTION_ECOCONFLICT_MENU_TT",
            "MD_settle",
            3,
            "MD_ECO",
        ),
        (
            "md_conflict",
            "MD_CAPTION_ECOCONFLICT_MENU_TT",
            "MD_conflict",
            3,
            "MD_CONFLICT",
        ),
    ] {
        v.push(prefixed(id, MissionCd, cap, numbered(stem, n, false), pre));
    }
    v.push(prefixed(
        "md_bonus",
        MissionCd,
        "MD_B_CAPTION_MENU_BONUS_TT",
        vec!["MD_Bonus".into()],
        "MD_BONUS",
    ));
    for (id, cap, stem, pre) in [
        ("md2_roman", "MD2_CAPTION_ROMAN", "MCD2_roman", "MD2_ROMAN"),
        (
            "md2_viking",
            "MD2_CAPTION_VIKING",
            "MCD2_viking",
            "MD2_VIKING",
        ),
        (
            "md2_trojan",
            "MD2_CAPTION_TROJAN",
            "MCD2_trojan",
            "MD2_TROJAN",
        ),
        ("md2_maya", "MD2_CAPTION_MAYAN", "MCD2_maya", "MD2_MAYAN"),
    ] {
        v.push(prefixed(id, NewWorld, cap, numbered(stem, 5, false), pre));
    }
    for (id, stem, pre) in [
        ("xmd3_roman", "XMD3_roman", "XMD3_ROMAN"),
        ("xmd3_viking", "XMD3_viking", "XMD3_VIKING"),
        ("xmd3_trojan", "XMD3_trojan", "XMD3_TROJAN"),
        ("xmd3_maya", "XMD3_maya", "XMD3_MAYAN"),
    ] {
        v.push(prefixed(
            id,
            Great,
            "XMD3_BUTTON_MAINMENU",
            numbered(stem, 4, false),
            pre,
        ));
    }
    v
}

fn prefixed(
    id: &'static str,
    pack: Pack,
    caption: &'static str,
    maps: Vec<String>,
    pre: &'static str,
) -> Campaign {
    // the prefixes are 'static strings; leak the four combined names once
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    camp(
        id,
        pack,
        caption,
        maps,
        leak(format!("{pre}_TITLE")),
        leak(format!("{pre}_BRIEFING")),
        leak(format!("{pre}_STORY")),
        leak(format!("{pre}_TIPS")),
    )
}

pub fn by_id(id: &str) -> Option<Campaign> {
    all().into_iter().find(|c| c.id == id)
}

/// The campaign and mission index of a campaign map (by file stem).
pub fn of_map(path: &Path) -> Option<(Campaign, usize)> {
    let stem = path.file_stem()?.to_string_lossy().to_ascii_lowercase();
    all().into_iter().find_map(|c| {
        let i = c.maps.iter().position(|m| m.to_ascii_lowercase() == stem)?;
        Some((c, i))
    })
}

/// Path of a campaign map in the installation (case-insensitive).
pub fn map_path(game_dir: &Path, stem: &str) -> Option<PathBuf> {
    let dir = wusel_formats::text::find_ci(&game_dir.join("Map"), "Campaign")?;
    wusel_formats::text::find_ci(&dir, &format!("{stem}.map"))
}

/// Tutorial map `n` (1..12).
pub fn tutorial_path(game_dir: &Path, n: usize) -> Option<PathBuf> {
    let dir = wusel_formats::text::find_ci(&game_dir.join("Map"), "Tutorial")?;
    wusel_formats::text::find_ci(&dir, &format!("Tutorial{n:02}.map"))
}

// ---- progress ----

/// Won campaign missions (map stems, lower case), stored one per line in
/// `progress.cfg` in the current account's save directory.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Progress {
    pub won: BTreeSet<String>,
}

fn progress_path() -> PathBuf {
    crate::platform::get().save_dir().join("progress.cfg")
}

impl Progress {
    pub fn load() -> Progress {
        Self::parse(&std::fs::read_to_string(progress_path()).unwrap_or_default())
    }

    fn parse(text: &str) -> Progress {
        Progress {
            won: text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("won = "))
                .map(|s| s.trim().to_ascii_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        }
    }

    fn to_text(&self) -> String {
        let mut s = String::from("# Wusel Engine campaign progress: won missions\n");
        for w in &self.won {
            s.push_str(&format!("won = {w}\n"));
        }
        s
    }

    pub fn save(&self) {
        let p = progress_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = std::fs::write(&p, self.to_text()) {
            log::warn!("writing {}: {e}", p.display());
        }
    }

    pub fn has_won(&self, stem: &str) -> bool {
        self.won.contains(&stem.to_ascii_lowercase())
    }

    /// Mission `i` of `c` can be played: the first one always, the others up
    /// to one past the furthest mission won (the original's campaign status,
    /// `WUSEL_UNLOCK_ALL` opens all).
    pub fn unlocked(&self, c: &Campaign, i: usize) -> bool {
        i == 0
            || std::env::var_os("WUSEL_UNLOCK_ALL").is_some()
            || c.maps.iter().skip(i - 1).any(|m| self.has_won(m))
    }

    /// Record a won campaign map; returns true if it was new.
    pub fn record_win(map: &Path) -> bool {
        let Some(stem) = map
            .file_stem()
            .map(|s| s.to_string_lossy().to_ascii_lowercase())
        else {
            return false;
        };
        let mut p = Progress::load();
        let new = p.won.insert(stem);
        if new {
            p.save();
        }
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_covers_all_campaign_maps() {
        let n: usize = all().iter().map(|c| c.maps.len()).sum();
        assert_eq!(n, 107, "every map of Map/Campaign belongs to a campaign");
        let c = by_id("ao_trojan").unwrap();
        assert_eq!(c.maps[4], "AO_trojan05");
        assert_eq!(c.briefing_name(4), "AO_TROJAN_BRIEFING_05");
        let (c, i) = of_map(Path::new("x/Map/Campaign/md_viking3.map")).unwrap();
        assert_eq!((c.id, i), ("md_conquer", 2));
        assert_eq!(by_id("dark").unwrap().title_name(9), "DARK_TITLE_10");
    }

    #[test]
    fn unlocking() {
        let c = by_id("roman").unwrap();
        let mut p = Progress::parse("won = roman01\n");
        assert!(p.unlocked(&c, 0) && p.unlocked(&c, 1) && !p.unlocked(&c, 2));
        p.won.insert("roman02".into());
        assert!(p.unlocked(&c, 2));
        assert_eq!(Progress::parse(&p.to_text()), p);
    }

    #[test]
    fn maps_exist_in_install() {
        let Some(d) = wusel_formats::install::find() else {
            return;
        };
        for c in all() {
            for m in &c.maps {
                assert!(map_path(&d, m).is_some(), "{m} missing");
            }
        }
        assert!(tutorial_path(&d, 12).is_some());
    }
}
