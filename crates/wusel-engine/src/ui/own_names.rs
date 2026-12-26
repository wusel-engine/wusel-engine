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
        folk::get(self.tribe)?;
        spell_of(self.tribe, k, |name| self.text_by_name(name), |good| self.good_name(good))
    }
}

/// What a tribe calls its spell `k`. `text`: a text of the game by its name.
fn spell_of(tribe: u8, k: u8, text: impl Fn(&str) -> String, good_name: impl Fn(u8) -> String) -> Option<String> {
    let own = folk::get(tribe);
    let name = match (folk::effect(tribe, k), own) {
        (Effect::Of(_, spell::CONVERT_GOODS), Some(f)) => {
            let (from, to) = f.converts();
            tr!("own-spell-convert", from = &good_name(from), to = &good_name(to))
        }
        (Effect::Of(_, spell::TERRAIN), Some(f)) => match f.terrain() {
            (16, 64) => tr!("own-spell-desert"),
            (128, _) => tr!("own-spell-thaw"),
            _ => tr!("own-spell-meadow"),
        },
        // that of one of the game's tribes has a name in its texts
        (Effect::Of(tribe, k), _) => {
            let whose = match tribe {
                0 => "GUI_CT_SPELLS_ROM",
                1 => "GUI_CT_SPELLS_VIK",
                2 => "GUI_CT_SPELLS_MAY",
                _ => "AO_GUI_CT_SPELLS_TRO",
            };
            text(&format!("{whose}{:02}_TT", k + 1))
        }
        (Effect::Pioneers, _) => tr!("own-spell-pioneers"),
        (Effect::BurnWood, _) => tr!("own-spell-burn-wood"),
        (Effect::Forest, _) => tr!("own-spell-forest"),
        (Effect::NoArrows, _) => tr!("own-spell-no-arrows"),
        (Effect::CallHelp, _) => tr!("own-spell-call-help"),
    };
    // (the texts of some buttons say more in further lines)
    let name = name.lines().next().unwrap_or_default().trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// The spells of all tribes that have priests: `SPELL_1@0` is the second one of the Romans.
/// `goods`: names by the symbolic names.
pub fn spell_titles(texts: &wusel_formats::text::Texts, goods: &std::collections::HashMap<String, String>) -> Vec<(String, String)> {
    let text = |name: &str| texts.by_name(name).unwrap_or_default().to_string();
    let good_name = |n: u8| {
        let known = || goods.get(wusel_formats::defines::name(wusel_formats::defines::GOODS, n.into())?).cloned();
        // (one with two names has both)
        good(n).or_else(known).map(|t| t.split(" / ").next().unwrap_or_default().to_string()).unwrap_or_else(|| format!("#{n}"))
    };
    let tribes = [0, 1, 2, 4].into_iter().chain(folk::all().iter().map(|f| f.tribe));
    let all = tribes.flat_map(|t| (0..8).map(move |k| (t, k)));
    all.filter_map(|(t, k)| Some((format!("SPELL_{k}@{t}"), spell_of(t, k, text, good_name)?))).collect()
}
