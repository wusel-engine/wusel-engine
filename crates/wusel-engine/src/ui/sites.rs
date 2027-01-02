//! What a house will do can be set while it is still built (option `site_settings`): its building
//! site has the same buttons of the game as the page of the finished house, at the same place, and
//! they open the same columns beside it. The working area has a button on every site anyway; where
//! the priests of a big temple go is chosen with that one, too.

use super::panels::sends_priests;
use super::{Extra, Ui, dark};
use wusel_formats::guidat::{Control, GuiDat};
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::ids::building;

/// The page of a building site.
pub(super) const PAGE: usize = 14;
/// Where there is room for a line of ours on it: between what is there and what is missing.
pub(super) const TOP: u16 = 240;
/// The button below that line with which a site is only levelled for now.
const LEVEL: f32 = 276.0;

pub(super) const WEAPONS: usize = 46;
pub(super) const TOOLS: usize = 47;
pub(super) const SOLDIERS: usize = 48;
pub(super) const GOODS: usize = 50;
pub(super) const VEHICLES: usize = 51;
pub(super) const TRADE: usize = 53;
/// The other column of markets and ports, with their destinations.
pub(super) const PARTNERS: usize = 54;

/// How a house is set while it is built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Way {
    /// With this column beside its page.
    Column(usize),
    /// Where a temple's new priests go is chosen on the map.
    Priests,
}

/// The buttons that the sites get: the page of the finished house, the number there, and where they
/// are on the site's page. (That for the destination of a market makes room for "this one first".)
pub(super) const BUTTONS: [(usize, u16, [u16; 2]); 7] = [
    (19, 1138, [160, 126]),
    (22, 344, [160, 126]),
    (23, 1623, [160, 126]),
    (24, 1381, [160, 126]),
    (17, 1061, [62, 132]),
    (17, 1057, [124, 126]),
    (17, 1060, [159, 126]),
];

pub(super) fn add(dat: &mut GuiDat) {
    let button = |&(page, id, [x, y]): &(usize, u16, [u16; 2])| -> Option<Control> {
        let k = dat.containers.get(page)?.as_ref()?.controls.iter().find(|k| k.id == id)?;
        Some(Control { x, y, ..k.clone() })
    };
    let all: Vec<Control> = BUTTONS.iter().filter_map(button).collect();
    if let Some(site) = dat.containers.get_mut(PAGE).and_then(Option::as_mut) {
        site.controls.extend(all);
    }
}

/// The column that belongs to the page of a finished house.
pub(super) fn column_of(page: usize, btype: u16) -> Option<usize> {
    match page {
        // (the files have a page 21 for him, which the original does not use)
        19 if btype == building::TOOLSMITH => Some(TOOLS),
        19 if btype == building::WEAPONSMITH => Some(WEAPONS),
        22 => Some(SOLDIERS),
        23 => Some(GOODS),
        24 => Some(VEHICLES),
        17 => Some(TRADE),
        _ => None,
    }
}

impl Ui {
    /// How the player can set this house while it is built. `None`: there is nothing to set but
    /// the working area, or the option is off.
    pub(super) fn way_for_site(&self, g: &Game, id: Id) -> Option<Way> {
        let (e, b) = (g.entities.get(id)?, g.entities.building(id)?);
        if !g.tweaks.site_settings || b.site.is_none() || self.dark && dark::makes(g, id) {
            return None;
        }
        let column = column_of(self.context_container(g, e.tribe, b.btype, false), b.btype);
        column.map(Way::Column).or_else(|| sends_priests(g, e.tribe, b.btype).then_some(Way::Priests))
    }

    /// The site of a house that has the page `finished` later shows the buttons of that page.
    pub(super) fn show_site_buttons(&mut self, way: Option<Way>, finished: usize) {
        for (page, id, _) in BUTTONS {
            self.set_hidden(PAGE, id, page != finished || !matches!(way, Some(Way::Column(_))));
        }
    }

    /// As long as there is something to level: whether the house is built at once or later. On a site
    /// that is only levelled the button stays until it is built after all.
    pub(super) fn offer_level_only(&mut self, g: &Game, id: Id) {
        let on = g.entities.building(id).and_then(|b| b.site.as_ref()).is_some_and(|s| s.only_level);
        if !on && !g.can_only_level(id) {
            return;
        }
        let Some(page) = self.container(PAGE) else { return };
        let place = [f32::from(page.x) + 16.0, f32::from(page.y) + LEVEL, 176.0, 24.0];
        let tip = Some(if on { tr!("ui-level-only-on") } else { tr!("ui-level-only-tip") });
        let order = vec![Command::LevelOnly { id, on: !on }];
        self.extras.push(Extra { on, tip, ..Extra::button(place, tr!("ui-level-only"), order) });
    }

    /// The chosen building, finished or not, is set with this column.
    pub(super) fn sets(&self, column: usize) -> bool {
        let ctx = &self.snap.ctx;
        ctx.id != 0 && ctx.sidebar == Some(column) && ctx.container != super::crush::PAGE
    }
}
