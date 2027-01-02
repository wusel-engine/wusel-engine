//! Who wears what: the settler of each campaign and of each person, and the
//! colours of the games.

use crate::{
    folk::{FOLKS, Folk},
    pieces::GAMES,
};
use std::collections::HashMap;
use wusel_ui::{
    draw::Color,
    node::{Id, id},
};

/// A settler and the colour of its clothes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dress {
    pub folk: Folk,
    pub color: u32,
}

const RED: u32 = 0xe0322b;
const BLUE: u32 = 0x2468f0;
const GREEN: u32 = 0x1b823c;
const YELLOW: u32 = 0xffc419;
const PURPLE: u32 = 0x8432dc;
const ORANGE: u32 = 0xff8a1f;
const CYAN: u32 = 0x22c7db;
const PINK: u32 = 0xff6faf;
const WHITE: u32 = 0xf6f2e8;
const BLACK: u32 = 0x3d3658;

/// What a folk wears where nothing else is said.
pub fn dress(f: Folk) -> u32 {
    match f {
        Folk::Settler | Folk::Roman => RED,
        Folk::Viking => BLUE,
        Folk::Maya => ORANGE,
        Folk::Trojan | Folk::Atlant => CYAN,
        Folk::Egypt | Folk::Empire => WHITE,
        Folk::Asia => GREEN,
        Folk::Amazon => 0x9c2230,
        Folk::Dark => BLACK,
        Folk::Nubian | Folk::Frisian => PINK,
        Folk::Japan => PURPLE,
        Folk::Barbar => RED,
        Folk::Forest => GREEN,
        Folk::Explorer => BLUE,
        Folk::Builder => YELLOW,
    }
}

/// Who tells the story of a campaign, by the names the catalogue gives them.
/// What is not here gets the settler of its game.
const TELLERS: [(&str, Folk, u32); 46] = [
    ("s1:missions", Folk::Settler, RED),
    ("s1:training", Folk::Builder, BLUE),
    ("s2:roman", Folk::Roman, WHITE),
    ("s2:world", Folk::Explorer, BLUE),
    ("s2:tutorial", Folk::Builder, GREEN),
    ("s2:adventures", Folk::Nubian, ORANGE),
    ("s3:tutorial", Folk::Builder, YELLOW),
    ("s3:roman", Folk::Roman, RED),
    ("s3:egyptian", Folk::Egypt, WHITE),
    ("s3:asian", Folk::Asia, GREEN),
    ("s3:amazon", Folk::Amazon, 0x9c2230),
    ("s3:amazons", Folk::Forest, GREEN),
    ("s3:gods", Folk::Empire, WHITE),
    ("s3:cd_roman", Folk::Roman, PURPLE),
    ("s3:cd_egyptian", Folk::Egypt, ORANGE),
    ("s3:cd_asian", Folk::Asia, RED),
    ("s4:tutorial", Folk::Builder, YELLOW),
    ("s4:roman", Folk::Roman, ORANGE),
    ("s4:viking", Folk::Viking, BLUE),
    ("s4:maya", Folk::Maya, ORANGE),
    ("s4:dark", Folk::Dark, BLACK),
    ("s4:trojan", Folk::Trojan, CYAN),
    ("s4:ao_roman", Folk::Roman, GREEN),
    ("s4:ao_viking", Folk::Viking, RED),
    ("s4:ao_maya", Folk::Maya, YELLOW),
    ("s4:ao_settle", Folk::Settler, GREEN),
    ("s4:add-on", Folk::Settler, GREEN),
    ("s4:md_dark", Folk::Dark, PURPLE),
    ("s4:md_historical", Folk::Empire, RED),
    ("s4:md_conquer", Folk::Roman, YELLOW),
    ("s4:md_eco", Folk::Builder, GREEN),
    ("s4:md_conflict", Folk::Viking, GREEN),
    ("s4:md_bonus", Folk::Settler, YELLOW),
    ("s4:md2_roman", Folk::Roman, BLUE),
    ("s4:md2_viking", Folk::Viking, YELLOW),
    ("s4:md2_trojan", Folk::Trojan, ORANGE),
    ("s4:md2_maya", Folk::Maya, RED),
    ("s4:new-world", Folk::Explorer, RED),
    ("s4:xmd3_roman", Folk::Explorer, RED),
    ("s4:xmd3_viking", Folk::Explorer, BLUE),
    ("s4:xmd3_trojan", Folk::Explorer, CYAN),
    ("s4:xmd3_maya", Folk::Explorer, ORANGE),
    ("wl:barbarians", Folk::Barbar, RED),
    ("wl:empire", Folk::Empire, WHITE),
    ("wl:atlanteans", Folk::Atlant, BLUE),
    ("wl:frisians", Folk::Frisian, BLUE),
];

/// The settler of each seat. Twelve that nobody mixes up.
const PEOPLE: [Folk; 12] = [
    Folk::Viking,
    Folk::Amazon,
    Folk::Settler,
    Folk::Nubian,
    Folk::Japan,
    Folk::Maya,
    Folk::Atlant,
    Folk::Frisian,
    Folk::Roman,
    Folk::Dark,
    Folk::Barbar,
    Folk::Egypt,
];

pub fn person(seat: usize) -> Folk {
    PEOPLE[seat % 12]
}

pub fn folk_name(f: Folk) -> &'static str {
    FOLKS.iter().find(|x| x.0 == f).map_or("settler", |x| x.1)
}

pub fn color(c: u32) -> Color {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}

/// Colours of a game by its badge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Game {
    pub color: Color,
    pub shade: Color,
    pub ink: Color,
}

pub fn game(badge: &str) -> Option<Game> {
    let (_, c, d, i) = GAMES.iter().find(|g| g.0 == badge)?;
    Some(Game { color: color(*c), shade: color(*d), ink: color(*i) })
}

/// Settlers by the id of a campaign.
pub struct Tellers(HashMap<Id, Dress>);

impl Tellers {
    pub fn new() -> Tellers {
        let mut map = HashMap::new();
        for (name, folk, color) in TELLERS {
            let d = Dress { folk, color };
            map.insert(id(&format!("campaign:{name}")), d);
            map.insert(id(&name.replace(':', "-")), d);
        }
        Tellers(map)
    }

    pub fn known(&self, of: Id) -> Option<Dress> {
        self.0.get(&of).copied()
    }

    pub fn of(&self, of: Id, badge: &str) -> Dress {
        self.known(of).unwrap_or_else(|| {
            let folk = match badge {
                "II" => Folk::Roman,
                "III" => Folk::Egypt,
                "IV" => Folk::Viking,
                "W" => Folk::Barbar,
                _ => Folk::Settler,
            };
            Dress { folk, color: dress(folk) }
        })
    }
}

impl Default for Tellers {
    fn default() -> Self {
        Tellers::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ui::theme::contrast;

    #[test]
    fn numbers_on_games_can_be_read() {
        for (name, ..) in GAMES {
            let g = game(name).unwrap();
            assert!(contrast(g.color, g.ink) >= 4.5, "{name}: {}", contrast(g.color, g.ink));
        }
    }

    #[test]
    fn twelve_people_are_twelve_settlers() {
        for a in 0..12 {
            for b in 0..a {
                assert_ne!(person(a), person(b));
            }
        }
    }
}
