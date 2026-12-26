//! The panels of a player with a guise: buildings, settlers and goods look there as they do on
//! the map.

use super::{Ctl, Ui, military::soldier_of, tables::OVERVIEW};
use wusel_formats::guidat::Control;
use wusel_game::ids::settler;

/// What the image of a control shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// A building type.
    House(u16),
    /// A settler type.
    Settler(u16),
    /// A good.
    Good(u8),
}

/// The pages of the build menu.
const BUILD: std::ops::RangeInclusive<usize> = 9..=13;
/// The page "find a settler".
const FIND: usize = 29;
/// Carriers, diggers and builders.
const BASIC: usize = 32;
/// The cargo of a ferry.
const FERRY: usize = 42;
/// The selected soldiers.
const SOLDIERS: usize = 45;
/// The first rank of those with swords: he stands for all soldiers.
pub(super) const SWORDSMAN: u16 = 29;

/// The first rank of the soldiers that only one tribe has: its medics, or what it has instead.
pub(crate) fn special_soldier_of(tribe: u8) -> u16 {
    match tribe {
        1 => 38,
        2 => 41,
        4 => 61,
        t => wusel_game::folk::get(t).map_or(35, |f| f.fighter),
    }
}

impl Ui {
    /// What control `k` of `container` shows; `None`: something that looks the same for everybody.
    pub(super) fn shown(&self, container: usize, k: &Control, st: &Ctl) -> Option<Shown> {
        if BUILD.contains(&container) {
            return self.build_buttons.get(&k.id).map(|&b| Shown::House(b));
        }
        if st.shown.is_some() || matches!(k.kind, 4 | 9 | 10) {
            return st.shown;
        }
        match (k.width, k.height) {
            (32, 32) => {
                let image = st.image.map_or(k.image, |i| i.0);
                let good = self.static_good.get(&image).or_else(|| self.button_good.get(&image));
                good.map(|&g| Shown::Good(g))
            }
            (28..=32, 44..=50) if st.image.is_none() => self.figure(container, k).map(Shown::Settler),
            _ => None,
        }
    }

    /// Whether a control of a page shows a settler of this type.
    pub(super) fn is_figure(&self, container: usize, k: &Control, stype: u16) -> bool {
        matches!((k.width, k.height), (28..=32, 44..=50)) && self.figure(container, k) == Some(stype)
    }

    /// The settler whose picture a control has in the original.
    fn figure(&self, container: usize, k: &Control) -> Option<u16> {
        let name = self.tname(k.tooltip);
        match (container, name) {
            (FIND, _) => self.sought(k.id),
            (BASIC, "GUI_JB_DIGGR_TT") => Some(settler::DIGGER),
            (BASIC, "GUI_JB_BUILD_TT") => Some(settler::BUILDER),
            (BASIC, "GUI_JB_CARR_TT") => Some(settler::CARRIER),
            (BASIC, _) if k.tooltip == 0xFFFF => Some(settler::CARRIER),
            (OVERVIEW, "GUI_TOTALSOLDIERS_TT") => Some(SWORDSMAN),
            // (there the healer stands for the tribe's third kind of soldiers)
            (FERRY, "GUI_JOB_HEALR_TT") => Some(self.special_soldier()),
            _ => {
                let soldier = || soldier_of(self.tribe, name).map(|s| s.0);
                let job = || self.tip_jobs.get(&k.tooltip).and_then(|j| j.first().copied());
                let free = || matches!(name, "GUI_JOB_CAR_TT" | "GUI_JOB_FREE_TT" | "AO_GUI_CTB_SETTLERS_LEFT").then_some(settler::CARRIER);
                let priest = || (container == SOLDIERS).then_some(settler::PRIEST);
                soldier().or_else(|| self.tip_spec.get(&k.tooltip).copied()).or_else(job).or_else(free).or_else(priest)
            }
        }
    }

    /// The first rank of the soldiers that only this tribe has.
    pub(super) fn special_soldier(&self) -> u16 {
        special_soldier_of(self.tribe)
    }

    /// Whom button `id` of the page "find a settler" looks for.
    pub(super) fn sought(&self, id: u16) -> Option<u16> {
        Some(match id {
            1236 => 29,
            1237 => 32,
            1238 => self.special_soldier(),
            1239 => 44,
            1240 => 50,
            1241 => 49,
            1242 => 46,
            1243 => 47,
            1244 => 48,
            1248 => 45,
            _ => return None,
        })
    }
}
