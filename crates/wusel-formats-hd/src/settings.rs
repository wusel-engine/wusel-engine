//! The player's choices in `settings/hd-settings.json`, a source of defaults
//! for our own options.

use crate::{Result, folder::HdFolder};
use serde_json::Value;
use wusel_formats::text::find_ci;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The small sheets were chosen.
    pub lite: bool,
    /// Ground, see [`crate::ground::Look::from_variant`].
    pub terrain: String,
    /// Interface theme (`Orig` or `S3`) of the Romans, Vikings, Maya, Trojans.
    pub themes: [String; 4],
    /// Colours of the first eight players; the HD graphics know no more.
    pub teams: [[u8; 3]; 8],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            lite: false,
            terrain: "Orig".into(),
            themes: std::array::from_fn(|_| "Orig".into()),
            teams: std::array::from_fn(|i| wusel_formats::gfx::PLAYER_COLORS[i]),
        }
    }
}

/// `RRGGBB`
fn colour(s: &str) -> Option<[u8; 3]> {
    let v = u32::from_str_radix(s, 16).ok().filter(|_| s.len() == 6)?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

impl Settings {
    /// Missing or odd values keep their default.
    pub fn parse(json: &[u8]) -> Self {
        let mut s = Self::default();
        let json = json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json);
        let v: Value = serde_json::from_slice(json).unwrap_or_default();
        let text = |key: &str| v.get(key)?.as_str().map(str::to_string);
        let on = |key: &str| v.get(key).and_then(Value::as_bool).unwrap_or(false);
        s.lite = on("LITE_MODE") && !on("FORCE_DISABLE_LITE_MODE");
        s.terrain = text("TERRAIN").unwrap_or(s.terrain);
        for (t, key) in s.themes.iter_mut().zip(["UI_ROMANS", "UI_WIKINGS", "UI_MAYA", "UI_TROJANS"]) {
            *t = text(key).unwrap_or(std::mem::take(t));
        }
        let names = ["RED", "BLUE", "GREEN", "YELLOW", "PURPLE", "ORANGE", "CYAN", "WHITE"];
        for (t, name) in s.teams.iter_mut().zip(names) {
            *t = text(&format!("TEAM_{name}")).and_then(|c| colour(&c)).unwrap_or(*t);
        }
        s
    }

    /// The defaults when the file does not exist.
    pub fn open(folder: &HdFolder) -> Result<Self> {
        let path = find_ci(&folder.root, "settings").and_then(|d| find_ci(&d, "hd-settings.json"));
        Ok(match path {
            Some(p) => Self::parse(&crate::read_file(&p)?),
            None => Self::default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_values_keep_the_default() {
        let s = Settings::parse(
            br#"{"LITE_MODE": true, "TERRAIN": "SnowOrig", "UI_MAYA": "S3", "UI_ROMANS": 7,
                 "TEAM_BLUE": "0035FF", "TEAM_RED": "red", "TEAM_CYAN": "+12345"}"#,
        );
        let d = Settings::default();
        assert!(s.lite);
        assert_eq!((s.terrain.as_str(), s.themes[0].as_str(), s.themes[2].as_str()), ("SnowOrig", "Orig", "S3"));
        assert_eq!((s.teams[1], s.teams[0]), ([0, 0x35, 0xFF], d.teams[0]));
        assert_eq!(Settings::parse(b"\xFF{"), d);
        assert_eq!(Settings::parse(b"[1]"), d);
    }
}
