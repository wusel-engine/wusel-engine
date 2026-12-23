// SPDX-License-Identifier: GPL-3.0-or-later

//! Which scenarios Widelands has for one player: `campaigns/campaigns.lua` and
//! `campaigns/tutorials.lua`.

use crate::loader::{Loader, Options};
use crate::po::Texts;
use crate::tree::{Res, Tree, Within};
use crate::{Error, Files, Result, map};

/// The group of translations with the texts of these files and the names of maps.
pub const TEXTS: &str = "maps";
/// Ends every campaign and says that there will be more.
const LAST: &str = "dummy";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Campaign {
    pub title: String,
    pub story: String,
    /// How hard it is, in a sentence.
    pub about: String,
    /// What the player plays: `empire`.
    pub tribe: String,
    /// The names of their folders without the ending: `emp01`.
    pub scenarios: Vec<String>,
    /// Names for what the player can choose, the easiest first; mostly empty.
    pub difficulties: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Campaigns {
    pub tutorials: Vec<String>,
    pub campaigns: Vec<Campaign>,
}

fn names(list: &Tree) -> Res<Vec<String>> {
    let name = |s: String| s.strip_suffix(".wmf").unwrap_or(&s).to_string();
    Ok(list.strings()?.into_iter().map(name).filter(|n| n != LAST).collect())
}

fn campaign(t: &Tree, levels: &[&Tree]) -> Res<Campaign> {
    let mut about = String::new();
    if let Some(d) = t.opt_table("difficulty")? {
        let level = d.opt_int("level", 1, 1000)?.and_then(|n| levels.get(n as usize - 1));
        about = level.map(|l| l.opt_str("descname")).transpose()?.flatten().unwrap_or_default();
        about = format!("{about} {}", d.opt_str("description")?.unwrap_or_default()).trim().to_string();
    }
    Ok(Campaign {
        title: t.str("descname")?,
        story: t.opt_str("description")?.unwrap_or_default(),
        about,
        tribe: t.opt_str("tribe")?.unwrap_or_default(),
        scenarios: names(t.table("scenarios")?)?,
        difficulties: t.opt_table("difficulties")?.map(|d| d.strings()).transpose()?.unwrap_or_default(),
    })
}

/// `files`: the data folder; `texts`: with the group [`TEXTS`].
pub fn read(files: &Files, texts: &Texts) -> Result<Campaigns> {
    let translate = |m: &crate::lua::Message| texts.message(m);
    let mut loader = Loader::new(files, &Options { translate: Some(&translate), ..Default::default() });
    let mut all = || -> Res<Campaigns> {
        let tutorials = names(&*loader.run_table("campaigns/tutorials.lua")?).within("tutorials")?;
        let list = loader.run_table("campaigns/campaigns.lua")?;
        let levels = list.opt_table("difficulties")?.map(|d| d.tables()).transpose()?.unwrap_or_default();
        let campaigns = list.table("campaigns")?.tables()?.into_iter().map(|c| campaign(c, &levels)).collect::<Res<_>>().within("campaigns")?;
        Ok(Campaigns { tutorials, campaigns })
    };
    all().map_err(Error::Invalid)
}

/// The name of a map and what its author says about it. `folder`: where it is
/// in `files`.
pub fn about(files: &Files, folder: &str, texts: &Texts) -> Option<(String, String)> {
    let info = map::Info::read(files, folder).ok()?;
    Some((texts.get(&info.name), texts.get(&info.description)))
}
