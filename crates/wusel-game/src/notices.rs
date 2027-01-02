//! What a game has to tell its players (`Game::notices`): attacks, losses, missing tools, finds.
//! The view shows them as messages. They last for one tick and are no part of the state.

use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::good;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// A soldier, the crew of a tower or a spell hit somebody or something of his.
    Attacked,
    /// A lookout tower sees enemies.
    Alarm,
    Sabotaged,
    /// The enemy took a tower of his.
    Captured,
    /// The enemy, or land that was lost, cost him a building.
    Destroyed,
    ShipSunk,
    /// No soldier can come into an empty tower.
    NoSoldiers,
    /// No carrier can be spared for a building or as a recruit.
    NoSettler,
    /// Nobody can take up a trade without this tool.
    NoTool(u8),
    NoWood,
    NoStone,
    NoFish,
    /// A hunter has not seen an animal for minutes (the original does not say so).
    NoAnimals,
    /// A finished cart has no donkey to draw it.
    NoDonkey,
    /// A cart's eco-sector lacks this good for a new settlement.
    CartLacks(u8),
    /// A geologist found some of this resource (high half of the resource byte).
    Found(u8),
    /// Enough of it for a mine.
    Mine(u8),
    /// A vehicle is finished.
    Vehicle { vtype: u8, tribe: u8 },
    StorageReady,
    /// The peace the players agreed on lasts five more minutes.
    PeaceSoon,
    /// The peace the players agreed on lasts one more minute.
    PeaceEnds,
    /// From now on everybody may be attacked.
    PeaceOver,
    /// War machines, warships and saboteurs have waited long enough, too.
    ArmsFree,
    /// He wanted to send somebody over the wall of peace.
    Wall,
}

impl Game {
    pub(crate) fn notice(&mut self, player: u8, at: Pos, what: Notice) {
        if player != 0 && !self.is_guest(player) && !self.gave_up(player) {
            self.notices.push((player, at, what));
        }
    }

    /// The same for the owner of an entity, where it stands.
    pub(crate) fn notice_for(&mut self, id: Id, what: Notice) {
        if let Some((player, at)) = self.entities.get(id).map(|e| (e.owner, e.pos)) {
            self.notice(player, at, what);
        }
    }

    /// Building `id` lacks a tool: only the tools of trades are worth a word.
    pub(crate) fn notice_tool(&mut self, id: Id, tool: u8) {
        if matches!(
            tool,
            good::AXE | good::BOW | good::HAMMER | good::PICKAXE | good::ROD | good::SAW | good::SCYTHE | good::SHOVEL
        ) {
            self.notice_for(id, Notice::NoTool(tool));
        }
    }
}
