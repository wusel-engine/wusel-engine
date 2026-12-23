//! Names of what only the engine's own tribes have (`wusel_game::folk`): the
//! game's texts do not know these goods, buildings, people and spells.

use super::Ui;
use wusel_formats::guidat::Control;
use wusel_game::folk::{self, Effect};
use wusel_game::ids::{building as b, good as g};
use wusel_game::magic::spell;

pub(super) fn building(btype: u16) -> Option<String> {
    Some(match btype {
        b::BREWERY => tr!("own-brewery"),
        b::RICEFARM => tr!("own-ricefarm"),
        b::DISTILLERY => tr!("own-distillery"),
        b::LABORATORY => tr!("own-laboratory"),
        // (has a name in the texts, but not on the button of every tribe)
        b::CHARCOALMAKER => tr!("own-charcoal-burner"),
        _ => return None,
    })
}

pub(super) fn good(good: u8) -> Option<String> {
    Some(match good {
        g::BEER => tr!("own-beer"),
        g::RICE => tr!("own-rice"),
        g::LIQUOR => tr!("own-liquor"),
        g::SLING => tr!("own-sling"),
        g::FIRELANCE => tr!("own-firelance"),
        g::NET => tr!("own-net"),
        g::BOLT => tr!("own-bolt"),
        _ => return None,
    })
}

/// The names of all of them, by the symbolic names.
pub fn own_titles() -> impl Iterator<Item = (String, String)> {
    use wusel_formats::own;
    let goods = own::GOODS.iter().map(|&(n, word)| (word, good(n as u8)));
    let buildings = own::BUILDING_TYPES.iter().map(|&(n, word)| (word, building(n as u16)));
    let soldiers = own::SETTLER_TYPES.iter().map(|&(n, word)| (word, soldier(n as u16)));
    goods.chain(buildings).chain(soldiers).filter_map(|(word, name)| Some((word.to_owned(), name?)))
}

/// A tribe's war machine.
pub(super) fn war_machine(tribe: u8) -> Option<String> {
    Some(match tribe {
        folk::EGYPTIANS => tr!("own-ballista"),
        folk::ASIANS => tr!("own-cannon"),
        folk::AMAZONS => tr!("own-gong"),
        folk::ROMANS_3 => tr!("own-catapult"),
        _ => return None,
    })
}

/// A special soldier with his level.
pub(super) fn soldier(stype: u16) -> Option<String> {
    let (f, level) = folk::soldier(stype)?;
    let name = match f.fighter {
        folk::SLINGER => tr!("own-slinger"),
        folk::FIRELANCER => tr!("own-firelancer"),
        folk::NETTHROWER => tr!("own-netthrower"),
        _ => tr!("own-standardbearer"),
    };
    Some(tr!("own-soldier", name = &name, level = level))
}

impl Ui {
    /// What a button of the kin's pages means for a tribe of our own, if that
    /// is something else: a building, a spell or a special soldier.
    pub(super) fn own_tip(&self, container: usize, k: &Control) -> Option<String> {
        folk::get(self.tribe)?;
        let name = self.tname(k.tooltip);
        if let Some(&b) = self.build_buttons.get(&k.id).filter(|_| (9..=13).contains(&container)) {
            return self.building_names.get(&b).cloned();
        }
        if let Some(k) = super::sidebars::spell_of(name) {
            return self.spell_name(k);
        }
        soldier(super::military::soldier_of(self.tribe, name)?.0)
    }

    fn spell_name(&self, k: u8) -> Option<String> {
        let f = folk::get(self.tribe)?;
        Some(match folk::effect(f.tribe, k) {
            Effect::Of(_, spell::CONVERT_GOODS) => {
                let (from, to) = f.converts();
                tr!("own-spell-convert", from = &self.good_name(from), to = &self.good_name(to))
            }
            Effect::Of(_, spell::TERRAIN) => match f.terrain() {
                (16, 64) => tr!("own-spell-desert"),
                (128, _) => tr!("own-spell-thaw"),
                _ => tr!("own-spell-meadow"),
            },
            // that of one of the game's tribes has a name in its texts
            Effect::Of(tribe, k) => {
                let whose = match tribe {
                    0 => "GUI_CT_SPELLS_ROM",
                    1 => "GUI_CT_SPELLS_VIK",
                    2 => "GUI_CT_SPELLS_MAY",
                    _ => "AO_GUI_CT_SPELLS_TRO",
                };
                self.text_by_name(&format!("{whose}{:02}_TT", k + 1))
            }
            Effect::Pioneers => tr!("own-spell-pioneers"),
            Effect::BurnWood => tr!("own-spell-burn-wood"),
            Effect::Forest => tr!("own-spell-forest"),
            Effect::NoArrows => tr!("own-spell-no-arrows"),
            Effect::CallHelp => tr!("own-spell-call-help"),
        })
        .filter(|s| !s.is_empty())
    }
}
