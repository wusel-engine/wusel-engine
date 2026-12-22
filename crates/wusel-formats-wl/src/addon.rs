// Copyright (C) 2020 - 2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Add-ons: folders named `<name>.wad` with a file `addon` that describes
//! them. The rest depends on the category: units with their `register.lua`
//! for a world, also `tribes/<tribe>/init.lua` for tribes,
//! `<tribe>.lua` for a starting condition, `init.lua` for a win condition.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::files::Files;
use crate::ini::Ini;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Tribes,
    World,
    Script,
    Map,
    Maps,
    MapGenerator,
    Campaign,
    WinCondition,
    StartingCondition,
    Theme,
    UiPlugin,
}

impl Category {
    const NAMES: [(&'static str, Category); 11] = [
        ("tribes", Category::Tribes),
        ("world", Category::World),
        ("script", Category::Script),
        ("map", Category::Map),
        ("maps", Category::Maps),
        ("map_generator", Category::MapGenerator),
        ("campaign", Category::Campaign),
        ("win_condition", Category::WinCondition),
        ("starting_condition", Category::StartingCondition),
        ("theme", Category::Theme),
        ("ui_plugin", Category::UiPlugin),
    ];

    /// Changes the rules: all players of a match need it.
    pub fn affects_match(self) -> bool {
        matches!(
            self,
            Category::Tribes
                | Category::World
                | Category::Script
                | Category::WinCondition
                | Category::StartingCondition
        )
    }

    /// Defines units, so it is part of what [`crate::load`] reads.
    pub fn has_units(self) -> bool {
        matches!(self, Category::Tribes | Category::World)
    }

    /// Must a required add-on of the category `other` be loaded before?
    pub fn loads_after(self, other: Category) -> bool {
        match self {
            Category::Script => other == Category::Script,
            _ => self.has_units() && other.has_units(),
        }
    }
}

/// `1.2.3`; the longer of two equal beginnings is newer.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Version(pub Vec<u32>);

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        // The oldest versions are called "build 21".
        if let Some(build) = text.strip_prefix("build ") {
            return Some(Version(vec![0, build.parse().ok()?]));
        }
        let digits = |p: &str| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit());
        let part = |p: &str| p.parse().ok().filter(|_| digits(p));
        let parts: Option<Vec<u32>> = text.split('.').map(part).collect();
        parts.map(Version)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let parts: Vec<String> = self.0.iter().map(u32::to_string).collect();
        f.write_str(&parts.join("."))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Addon {
    /// The name of its folder, with `.wad`; other add-ons and maps refer to it.
    pub name: String,
    pub descname: String,
    pub description: String,
    pub author: String,
    pub version: Version,
    pub category: Category,
    /// Names of other add-ons.
    pub requires: Vec<String>,
    pub sync_safe: bool,
    pub min_version: Option<Version>,
    pub max_version: Option<Version>,
}

/// Folder of the add-ons in the tree of files.
pub const FOLDER: &str = "addons";

impl Addon {
    /// Reads the file `addon`.
    pub fn parse(name: &str, text: &str) -> Result<Addon> {
        let bad = |what: String| Error::Invalid(format!("add-on {name}: {what}"));
        let ini = Ini::parse(text).map_err(bad)?;
        let section = ini.section("global").or(ini.sections.first());
        let section = section.ok_or_else(|| bad("empty description".into()))?;
        let required = |key: &str| {
            let value = section.get(key).map(String::from);
            value.ok_or_else(|| bad(format!("'{key}' is missing")))
        };
        let version = |key: &str, text: &str| match text {
            "" => Ok(None),
            _ => match Version::parse(text) {
                Some(version) => Ok(Some(version)),
                None => Err(bad(format!("'{key}' is no version: '{text}'"))),
            },
        };
        let category = required("category")?;
        let known = Category::NAMES.iter().find(|c| c.0 == category);
        let requires = required("requires")?;
        let requires = requires.split(',').map(str::trim);
        Ok(Addon {
            name: name.into(),
            descname: required("name")?,
            description: required("description")?,
            author: required("author")?,
            version: version("version", &required("version")?)?
                .ok_or_else(|| bad("'version' is empty".into()))?,
            category: known
                .ok_or_else(|| bad(format!("unknown category '{category}'")))?
                .1,
            requires: requires
                .filter(|r| !r.is_empty())
                .map(String::from)
                .collect(),
            sync_safe: section.flag("sync_safe").unwrap_or(false),
            min_version: version("min_wl_version", &section.text("min_wl_version"))?,
            max_version: version("max_wl_version", &section.text("max_wl_version"))?,
        })
    }

    /// Opens an add-on, a folder or a zip archive, and mounts it where the
    /// scripts expect it. The name is that of the folder or archive.
    pub fn mount(files: &mut Files, path: &Path) -> Result<Addon> {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let name = name.strip_suffix(".zip").unwrap_or(name);
        let name = match name.ends_with(".wad") {
            true => name.to_string(),
            false => format!("{name}.wad"),
        };
        // Looked at first on its own: a broken one should not stay mounted.
        let mut alone = Files::new();
        alone.mount("", path)?;
        let addon = Addon::parse(&name, &alone.read_text("addon")?)?;
        files.mount(&addon.folder(), path)?;
        Ok(addon)
    }

    pub fn folder(&self) -> String {
        format!("{FOLDER}/{}", self.name)
    }

    /// Made for this version of Widelands?
    pub fn supports(&self, version: &Version) -> bool {
        self.min_version.as_ref().is_none_or(|min| version >= min)
            && self.max_version.as_ref().is_none_or(|max| version <= max)
    }

    /// The script of a starting-condition add-on for a tribe.
    pub fn starting_condition(&self, files: &Files, tribe: &str) -> Option<String> {
        let path = format!("{}/{tribe}.lua", self.folder());
        (self.category == Category::StartingCondition && files.exists(&path)).then_some(path)
    }
}

/// An add-on that a match or a map needs. The order matters: units of later
/// ones replace those of earlier ones.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needed {
    pub name: String,
    pub version: Version,
}

/// What every player of a match must have, from the add-ons that the host has
/// switched on: those that change the rules, and everything they require.
pub fn needed_for_match(enabled: &[Addon]) -> Vec<Needed> {
    let mut names: Vec<&str> = Vec::new();
    let mut open: Vec<&str> = enabled
        .iter()
        .filter(|a| a.category.affects_match())
        .map(|a| &*a.name)
        .collect();
    while let Some(name) = open.pop() {
        if !names.contains(&name) {
            names.push(name);
            let addon = enabled.iter().find(|a| a.name == name);
            open.extend(addon.iter().flat_map(|a| a.requires.iter().map(|r| &**r)));
        }
    }
    let wanted = enabled.iter().filter(|a| names.contains(&&*a.name));
    wanted
        .map(|a| Needed {
            name: a.name.clone(),
            version: a.version.clone(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The match cannot start without it.
    Missing(Needed),
    /// Often works, but the players must have the same one.
    WrongVersion { needed: Needed, found: Version },
}

/// Compares what a match needs with what is installed.
pub fn check(needed: &[Needed], installed: &[Addon]) -> Vec<Problem> {
    let mut out = Vec::new();
    for needed in needed {
        match installed.iter().find(|a| a.name == needed.name) {
            None => out.push(Problem::Missing(needed.clone())),
            Some(addon) if addon.version != needed.version => out.push(Problem::WrongVersion {
                needed: needed.clone(),
                found: addon.version.clone(),
            }),
            Some(_) => {}
        }
    }
    out
}

/// Sorts add-ons so that required ones come first and otherwise keeps their
/// order. Names in `Err` are required but not in the list, or in a circle.
pub fn load_order(addons: &[Addon]) -> std::result::Result<Vec<Addon>, Vec<String>> {
    let by_name: BTreeMap<&str, &Addon> = addons.iter().map(|a| (&*a.name, a)).collect();
    let mut missing = Vec::new();
    for addon in addons {
        for name in &addon.requires {
            if !by_name.contains_key(&**name) && !missing.contains(name) {
                missing.push(name.clone());
            }
        }
    }
    if !missing.is_empty() {
        return Err(missing);
    }
    let mut out: Vec<Addon> = Vec::new();
    let mut left: Vec<&Addon> = addons.iter().collect();
    while !left.is_empty() {
        let ready = left.iter().position(|a| {
            a.requires.iter().all(|name| {
                let other = by_name[&**name].category;
                !a.category.loads_after(other) || out.iter().any(|o| o.name == *name)
            })
        });
        match ready {
            Some(at) => out.push(left.remove(at).clone()),
            None => return Err(left.iter().map(|a| a.name.clone()).collect()),
        }
    }
    Ok(out)
}
