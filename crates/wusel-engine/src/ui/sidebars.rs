//! Side bars of the selected-units panel: control groups (container 55)
//! and the priests' spells (container 56, `Command::CastSpell`).

use super::{Ui, UiEvent};
use std::collections::HashMap;
use wusel_drawings::small::Spell as Drawn;
use wusel_formats::guidat::{Control, GuiDat};
use wusel_game::folk::{self, Effect, Folk};
use wusel_game::game::Game;
use wusel_game::ids::good;
use wusel_game::magic::spell;

/// The container with the spells.
const SPELLS: usize = 56;

/// What the button of a spell shows for a tribe of our own, if it is not what its kin has there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    /// Our drawing: no tribe of the game has such a spell.
    Drawn(Drawn),
    /// That of another tribe: set of pictures, picture and pressed picture.
    Of(u32, u16, u16),
}

fn drawn(effect: Effect) -> Option<Drawn> {
    Some(match effect {
        Effect::Of(..) => return None,
        Effect::Pioneers => Drawn::Pioneers,
        Effect::BurnWood => Drawn::BurnWood,
        Effect::Forest => Drawn::Forest,
        Effect::NoArrows => Drawn::NoArrows,
        Effect::CallHelp => Drawn::CallHelp,
    })
}

/// What a tribe makes of what, of its goods or of the ground.
fn makes(f: &Folk, spell: u8) -> Option<Drawn> {
    match spell {
        spell::CONVERT_GOODS => Some(match f.converts() {
            (good::FISH, good::MEAT) => Drawn::FishToMeat,
            (good::STONE, good::IRONBAR) => Drawn::StoneToIron,
            (good::GOLDBAR, good::STONE) => Drawn::GoldToStone,
            (good::IRONBAR, good::GOLDBAR) => Drawn::IronToGold,
            _ => return None,
        }),
        spell::TERRAIN => Some(match f.terrain() {
            (80, 16) => Drawn::Drain,
            (128, 32) => Drawn::Thaw,
            (16, 64) => Drawn::MakeDesert,
            (64, 16) => Drawn::MakeMeadow,
            _ => return None,
        }),
        _ => None,
    }
}

/// The buttons of the spells that a tribe of our own does not have from its kin, by control.
/// `pages`: the panels of one of the game's tribes, and their set of pictures.
pub(super) fn buttons<'a>(tribe: u8, dat: &GuiDat, tname: impl Fn(u16) -> &'a str, pages: impl Fn(u8) -> Option<(u32, GuiDat)>) -> HashMap<u16, Button> {
    let Some(f) = folk::get(tribe) else { return HashMap::new() };
    let find = |dat: &GuiDat| -> Vec<(u8, u16, u16, u16)> {
        let all = dat.containers.get(SPELLS).into_iter().flatten().flat_map(|c| &c.controls);
        all.filter_map(|k| Some((spell_of(tname(k.tooltip))?, k.id, k.image, k.pressed_image))).collect()
    };
    let mut others = HashMap::new();
    let mut all = HashMap::new();
    for (n, id, ..) in find(dat) {
        let effect = folk::effect(tribe, n);
        let button = match effect {
            Effect::Of(_, spell @ (spell::GIFT | spell::CONVERT_GOODS | spell::TERRAIN)) => makes(f, spell).map(Button::Drawn),
            Effect::Of(whose, there) if (whose, there) != (f.kin, n) => {
                let page = others.entry(whose).or_insert_with(|| pages(whose).map(|(set, dat)| (set, find(&dat))));
                let theirs = page.as_ref().and_then(|(set, list)| Some((*set, list.iter().find(|s| s.0 == there)?)));
                theirs.map(|(set, s)| Button::Of(set, s.2, s.3))
            }
            _ => drawn(effect).map(Button::Drawn),
        };
        all.extend(button.map(|b| (id, b)));
    }
    all
}

/// Spell index 0..7 of a spell button (`GUI_CT_SPELLS_<TRIBE>nn_TT`).
pub(super) fn spell_of(name: &str) -> Option<u8> {
    let rest = name.strip_prefix("GUI_CT_SPELLS_")?.strip_suffix("_TT")?;
    let digits: String = rest
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let n: u8 = digits.chars().rev().collect::<String>().parse().ok()?;
    (1..=8).contains(&n).then(|| n - 1)
}

/// Group number 1..9 of a group button (`GUI_GROUP_n_TT`).
fn group_of(name: &str) -> Option<u8> {
    name.strip_prefix("GUI_GROUP_")?
        .strip_suffix("_TT")?
        .parse()
        .ok()
}

impl Ui {
    /// Open or close a side bar (slot 3).
    pub(super) fn toggle_sidebar(&mut self, c: usize) {
        if self.is_open(c) {
            self.close_slot(3);
        } else {
            self.open_container(c);
        }
        if c != 56 {
            self.spell = None;
        }
    }

    pub(super) fn fill_magic(&mut self, g: &Game) {
        let Some(cont) = self.container(SPELLS).cloned() else {
            return;
        };
        let p = self.player;
        let mana = g
            .players
            .get(p.saturating_sub(1) as usize)
            .map_or(0, |s| s.mana) as i32;
        for k in &cont.controls {
            let Some(spell) = spell_of(self.tname(k.tooltip)) else {
                continue;
            };
            let cost = g.spell_cost(p, spell).max(1);
            let row = |l: &&Control| l.kind == 4 && (l.y as i32 - (k.y as i32 + 10)).abs() <= 8;
            let left = cont
                .controls
                .iter()
                .filter(row)
                .find(|l| l.x < k.x)
                .map(|l| l.id);
            let right = cont
                .controls
                .iter()
                .filter(row)
                .find(|l| l.x > k.x)
                .map(|l| l.id);
            if let Some(l) = left {
                self.set_text(56, l, (mana / cost).to_string());
            }
            if let Some(l) = right {
                self.set_text(56, l, cost.to_string());
            }
            self.set_disabled(56, k.id, mana < cost);
            self.set_pressed(56, k.id, self.spell == Some(spell));
        }
    }

    pub(super) fn magic_action(&mut self, k: &Control) -> Option<UiEvent> {
        let spell = spell_of(self.tname(k.tooltip))?;
        // choose the spell; clicks on the map with the right button cast it
        let on = self.spell != Some(spell);
        self.leave_modes();
        self.spell = on.then_some(spell);
        Some(UiEvent::Clicked)
    }

    pub(super) fn fill_groups(&mut self, g: &Game) {
        let Some(cont) = self.container(55).cloned() else {
            return;
        };
        let groups = g
            .mil
            .players
            .get(self.player.saturating_sub(1) as usize)
            .map(|m| m.groups.clone())
            .unwrap_or_default();
        let me = self.player;
        let count = |n: u8| {
            groups.get(n as usize).map_or(0, |v| {
                v.iter()
                    .filter(|&&id| crate::mil_view::selectable(g, me, id))
                    .count()
            })
        };
        for k in &cont.controls {
            if let Some(n) = group_of(self.tname(k.tooltip)) {
                // the number plate left of the button
                let plate = cont
                    .controls
                    .iter()
                    .find(|l| l.kind == 6 && l.x < k.x && (l.y as i32 - k.y as i32).abs() <= 8)
                    .map(|l| l.id);
                if let Some(l) = plate {
                    let c = count(n);
                    self.set_text(55, l, if c > 0 { c.to_string() } else { String::new() });
                }
            }
        }
    }

    pub(super) fn group_action(&mut self, k: &Control) -> Option<UiEvent> {
        group_of(self.tname(k.tooltip)).map(UiEvent::SelectGroup)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert_eq!(spell_of("GUI_CT_SPELLS_ROM01_TT"), Some(0));
        assert_eq!(spell_of("GUI_CT_SPELLS_VIK08_TT"), Some(7));
        assert_eq!(spell_of("GUI_CT_SPELLS_ROM09_TT"), None);
        assert_eq!(group_of("GUI_GROUP_7_TT"), Some(7));
    }
}
