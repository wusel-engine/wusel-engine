//! What a house will do can be set while it is still built (option `site_settings`): the column
//! with it stands beside the building site's own page, just as beside that of the finished house,
//! and a button below the delivered goods opens and shuts it. Markets and ports are set on their
//! own page, so there the button leads to it. The working area has the game's own button on every
//! site; houses with nothing else to set get none of ours.

use super::panels::{LEFT, WIDE, sends_priests};
use super::{Extra, Local, Ui, dark};
use wusel_formats::guidat::Container;
use wusel_game::entity::Id;
use wusel_game::game::Game;
use wusel_game::ids::building;

/// Where the button is on the page of a site: between what is there and what is missing.
const TOP: f32 = 240.0;

pub(super) const WEAPONS: usize = 46;
pub(super) const TOOLS: usize = 47;
pub(super) const SOLDIERS: usize = 48;
pub(super) const GOODS: usize = 50;
pub(super) const VEHICLES: usize = 51;
pub(super) const TRADE: usize = 53;

/// How a house is set while it is built.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Way {
    /// With this column beside the site's page.
    Column(usize),
    /// On the page of the finished house.
    House,
    /// Where a temple's new priests go is chosen on the map.
    Priests,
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

/// What the button says: what there is to set.
fn words(way: Way) -> String {
    match way {
        Way::Column(SOLDIERS) => tr!("ui-site-soldiers"),
        Way::Column(GOODS) => tr!("ui-site-goods"),
        Way::Column(_) => tr!("ui-site-production"),
        Way::House => tr!("ui-site-trade"),
        Way::Priests => tr!("ui-priests-place"),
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
        match column_of(self.context_container(g, e.tribe, b.btype, false), b.btype) {
            Some(TRADE) => Some(Way::House),
            Some(column) => Some(Way::Column(column)),
            None => sends_priests(g, e.tribe, b.btype).then_some(Way::Priests),
        }
    }

    /// The button for it on the site's page.
    pub(super) fn add_way(&mut self, page: &Container, id: Id, way: Way) {
        let (what, on) = match way {
            Way::Column(c) => (Local::Column(c), self.is_open(c)),
            Way::House => (Local::SetUp(Some(id)), false),
            Way::Priests => (Local::WorkArea(id), self.work_area == Some(id)),
        };
        let place = [f32::from(page.x) + LEFT, f32::from(page.y) + TOP, WIDE, 26.0];
        self.extras.push(Extra { on, ..Extra::local(place, words(way), what) });
    }

    /// The chosen building, finished or not, is set with this column.
    pub(super) fn sets(&self, column: usize) -> bool {
        let ctx = &self.snap.ctx;
        ctx.id != 0 && ctx.sidebar == Some(column) && ctx.container != super::crush::PAGE
    }
}
