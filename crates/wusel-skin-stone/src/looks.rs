// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose head stands for a game or a campaign, and the colours of the games.

use std::collections::HashMap;
use wusel_ui::{
    draw::Color,
    node::{Id, id},
};

/// Heads by the names the catalogue gives campaigns and games.
const CAMPAIGNS: [(&str, &str); 51] = [
    ("s1:missions", "legion"),
    ("s1:training", "smith"),
    ("s2:roman", "roman3"),
    ("s2:world", "roman"),
    ("s2:tutorial", "smith"),
    ("s2:adventures", "mayan"),
    ("s3:tutorial", "smith"),
    ("s3:roman", "roman3"),
    ("s3:egyptian", "egyptian"),
    ("s3:asian", "asian"),
    ("s3:amazon", "amazon"),
    ("s3:amazons", "amazon"),
    ("s3:gods", "egyptian"),
    ("s3:cd_roman", "legion"),
    ("s3:cd_egyptian", "egyptian"),
    ("s3:cd_asian", "asian"),
    ("s4:tutorial", "smith"),
    ("s4:roman", "roman"),
    ("s4:viking", "viking"),
    ("s4:maya", "mayan"),
    ("s4:dark", "legion"),
    ("s4:trojan", "trojan"),
    ("s4:ao_roman", "legion"),
    ("s4:ao_viking", "viking"),
    ("s4:ao_maya", "mayan"),
    ("s4:ao_settle", "smith"),
    ("s4:add-on", "smith"),
    ("s4:md_dark", "roman3"),
    ("s4:md_historical", "roman3"),
    ("s4:md_conquer", "legion"),
    ("s4:md_eco", "smith"),
    ("s4:md_conflict", "viking"),
    ("s4:md_bonus", "roman"),
    ("s4:md2_roman", "roman"),
    ("s4:md2_viking", "viking"),
    ("s4:md2_trojan", "trojan"),
    ("s4:md2_maya", "mayan"),
    ("s4:new-world", "roman"),
    ("s4:xmd3_roman", "roman"),
    ("s4:xmd3_viking", "viking"),
    ("s4:xmd3_trojan", "trojan"),
    ("s4:xmd3_maya", "mayan"),
    ("wl:barbarians", "smith"),
    ("wl:empire", "legion"),
    ("wl:atlanteans", "trojan"),
    ("wl:frisians", "viking"),
    // the games themselves
    ("folder:s1", "legion"),
    ("folder:s2", "roman3"),
    ("folder:s3", "egyptian"),
    ("folder:s4", "roman"),
    ("folder:wl", "smith"),
];

pub struct Medals(HashMap<Id, &'static str>);

impl Medals {
    pub fn new() -> Medals {
        let mut map = HashMap::new();
        for (name, head) in CAMPAIGNS {
            if name.starts_with("folder:") {
                map.insert(id(name), head);
                continue;
            }
            map.insert(id(&format!("campaign:{name}")), head);
            map.insert(id(&name.replace(':', "-")), head);
        }
        Medals(map)
    }

    pub fn known(&self, of: Id) -> Option<&'static str> {
        self.0.get(&of).copied()
    }

    /// Whoever is not known gets somebody of their game.
    pub fn of(&self, of: Id, badge: &str) -> &'static str {
        self.known(of).unwrap_or(match badge {
            "I" => "legion",
            "II" => "roman3",
            "III" => "egyptian",
            "W" => "smith",
            _ => "roman",
        })
    }
}

/// The head of a tribe, such as `s4-1`.
pub fn of_tribe(tag: &str) -> &'static str {
    match tag {
        "s4-0" | "s2-0" => "roman",
        "s4-1" | "s2-1" | "wl-0" => "viking",
        "s4-2" => "mayan",
        "s4-4" | "wl-2" => "trojan",
        "s3-0" | "wl-1" => "roman3",
        "s3-1" | "s2-3" => "egyptian",
        "s3-2" | "s2-2" => "asian",
        "s3-3" | "wl-4" => "amazon",
        "s4-3" => "legion",
        _ => "smith",
    }
}

impl Default for Medals {
    fn default() -> Self {
        Medals::new()
    }
}

/// The glaze of a game's coin, by its badge.
pub fn game(badge: &str) -> Option<Color> {
    let c = match badge {
        "I" => [0x2f, 0x6b, 0x3a],
        "II" => [0x8a, 0x3b, 0x22],
        "III" => [0x2b, 0x5e, 0x96],
        "IV" => [0x8c, 0x1f, 0x2c],
        "W" => [0x5a, 0x44, 0x7e],
        _ => return None,
    };
    Some([c[0], c[1], c[2], 255])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_head_is_there() {
        for (name, head) in CAMPAIGNS {
            assert!(crate::chisel::HEADS.contains(&head), "{name}: {head}");
        }
    }
}
