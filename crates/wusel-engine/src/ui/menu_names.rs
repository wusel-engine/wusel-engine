//! The option `menu_names`: short names on the pictures of the building menu, small and white, in
//! the middle of the lower edge. A name has the width of its button and at most two lines, so that
//! it never lies on a neighbour or on a number beside it.

use super::{Ui, own_names, tables};
use wusel_formats::guidat::Control;
use wusel_game::folk;
use wusel_game::ids::building;

/// The template of the letters (white, bold, with a shadow), and how large they are of its size.
pub(super) const FONT: u8 = 11;
pub(super) const SCALE: f32 = 12.0 / 14.0;
/// From one line to the next.
pub(super) const LINE: f32 = 11.0;
/// Letters do not get smaller than this, however long a name is.
const SMALLEST: f32 = 0.7;

/// `name` in one line or two, and how large its letters are (1: as asked) to fit into `width`. A
/// `|` is where a word may be divided.
pub(super) fn lines(name: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> (Vec<String>, f32) {
    let whole = name.replace('|', "");
    let long = measure(&whole);
    if long <= width {
        return (vec![whole], 1.0);
    }
    let mut best = (vec![whole], long);
    let wide = |c: char| ('\u{2e80}'..='\u{9fff}').contains(&c);
    let mut before = None;
    for (i, c) in name.char_indices() {
        let halves = match c {
            ' ' => Some((name[..i].to_string(), &name[i + 1..])),
            '|' => Some((format!("{}-", &name[..i]), &name[i + 1..])),
            _ if wide(c) && before.is_some_and(wide) => Some((name[..i].to_string(), &name[i..])),
            _ => None,
        };
        before = Some(c);
        let Some((upper, lower)) = halves else { continue };
        let (upper, lower) = (upper.replace('|', ""), lower.replace('|', ""));
        let needs = measure(&upper).max(measure(&lower));
        if needs < best.1 {
            best = (vec![upper, lower], needs);
        }
    }
    (best.0, (width / best.1).clamp(SMALLEST, 1.0))
}

impl Ui {
    /// The short name for a button of the pages for building.
    pub(super) fn menu_name(&self, page: usize, k: &Control) -> Option<String> {
        if !(9..=13).contains(&page) || k.kind != 3 {
            return None;
        }
        let word = tables::abbr(self.tname(k.tooltip), tables::BUILD_PREFIXES);
        if word == Some("EYECATCHERGENERAL") && !self.dark {
            return Some(tr!("short-ornaments"));
        }
        let &b = self.build_buttons.get(&k.id)?;
        if self.dark {
            return self.building_names.get(&b).cloned();
        }
        let mut word = word?;
        if folk::get(self.tribe).is_some() {
            if let Some(name) = own_names::building(b) {
                return Some(name);
            }
            // (all of them keep pigs, and a button can stand for another house than with their kin)
            let sym = wusel_formats::defines::name(wusel_formats::defines::BUILDING_TYPES, i32::from(b))?;
            let sym = sym.trim_start_matches("BUILDING_");
            word = match b {
                building::ANIMALRANCH => "PIGF",
                _ => tables::BUILD_BUTTONS.iter().find(|(_, names)| names.contains(&sym))?.0,
            };
        }
        let key = format!("short-{}", if word == "SULM" { "sulfm".into() } else { word.to_lowercase() });
        // (a button nobody has a short name for keeps its picture alone)
        Some(tr!(&key)).filter(|name| *name != key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As wide as in the menu, about.
    fn measure(s: &str) -> f32 {
        s.chars().map(|c| if c as u32 > 0x2e80 { 12.0 } else { 6.5 }).sum()
    }

    #[test]
    fn a_long_name_is_divided_where_it_may_be() {
        let of = |name| lines(name, 62.0, measure);
        assert_eq!(of("Sawmill"), (vec!["Sawmill".into()], 1.0));
        assert_eq!(of("Stone|cutter").0, ["Stone-", "cutter"]);
        assert_eq!(of("Medium house").0, ["Medium", "house"]);
        assert_eq!(of("向日葵农场").0, ["向日葵农场"]);
        assert_eq!(of("向日葵农场场").0.len(), 2);
        let (one, small) = of("Unteilbarkeit");
        assert!(one.len() == 1 && small < 1.0 && small >= SMALLEST);
    }

    /// Every tribe's buttons have one, those of our own tribes too (with the installed game only).
    #[test]
    fn every_button_has_a_name() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        for tribe in wusel_match::GameId::S4.all_tribes() {
            let ui = Ui::new(&dir, tribe, rules.names()).unwrap();
            for page in 9..=13 {
                for k in ui.container(page).unwrap().controls.iter().filter(|k| ui.build_buttons.contains_key(&k.id)) {
                    let name = ui.menu_name(page, k).unwrap_or_default();
                    assert!(!name.is_empty(), "tribe {tribe}, page {page}: {}", ui.tname(k.tooltip));
                }
            }
        }
    }

    /// In every language: at most two lines of the button's width, hardly smaller than the others.
    #[test]
    fn all_short_names_fit() {
        let mut text = crate::text::TextRenderer::new().unwrap();
        for (language, ftl) in crate::tr::CATALOGS {
            let mut seen = 0;
            for line in ftl.lines().filter(|l| l.starts_with("short-")) {
                let (key, name) = line.split_once(" = ").unwrap();
                let (lines, small) = lines(name, 62.0, |s| text.line_width(s, FONT) * SCALE);
                assert!(lines.len() <= 2 && small > 0.8, "{language}, {key}: {lines:?} at {small}");
                seen += 1;
            }
            // every button of the game, and the one for the ornaments
            for (word, _) in tables::BUILD_BUTTONS.iter().filter(|b| b.0 != "SULM") {
                assert!(ftl.contains(&format!("\nshort-{} = ", word.to_lowercase())), "{language}: {word}");
            }
            assert_eq!(seen, tables::BUILD_BUTTONS.len(), "{language}");
        }
    }
}
