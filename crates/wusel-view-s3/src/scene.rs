// SPDX-License-Identifier: GPL-3.0-or-later

//! What the view is told about a match: plain data, filled in by whoever knows
//! the rules' state. The view keeps nothing about things between two frames,
//! so an adapter can write the lists new for every frame. Lists may contain
//! things outside the picture; with many of them it is cheaper to leave those
//! out ([`crate::View::visible`]).

use crate::{
    grid,
    look::{Lent, NatureInfo, ShotKind, Spell},
};
use wusel_formats_s3::contents::{
    Action, Building, Direction, Good, Landscape, People, Settler, ui,
};

/// Fog values: how much a player sees of a point, 0 to 100.
pub const VISIBLE: u8 = 100;
/// Seen once: the land is dark, settlers are hidden.
pub const EXPLORED: u8 = 50;
pub const UNEXPLORED: u8 = 0;

/// Owner of points that belong to nobody.
pub const NOBODY: u8 = 255;

#[derive(Debug, Clone, Default)]
pub struct SceneData {
    /// Milliseconds of game time, for everything that moves by itself.
    pub time: u64,
    pub land: Land,
    /// By player number.
    pub players: Vec<PlayerView>,
    pub buildings: Vec<BuildingView>,
    pub settlers: Vec<SettlerView>,
    pub ships: Vec<ShipView>,
    pub ship_sites: Vec<ShipSiteView>,
    pub stacks: Vec<StackView>,
    pub nature: Vec<NatureView>,
    pub shots: Vec<ShotView>,
    pub effects: Vec<EffectView>,
    /// Landing places of ships.
    pub docks: Vec<DockView>,
    pub marks: Marks,
}

/// The map itself; all lists have `width * height` entries, row after row.
#[derive(Debug, Clone)]
pub struct Land {
    pub width: u32,
    pub height: u32,
    pub heights: Vec<u8>,
    /// Land pixels per step of height: [`grid::HEIGHT_STEP`] or
    /// [`grid::FILE_HEIGHT_STEP`].
    pub height_step: f32,
    pub rows: grid::Rows,
    pub landscape: Vec<Landscape>,
    /// See [`VISIBLE`]. Values between are drawn as such, so the fog can fade
    /// in and out. Empty: everything is visible.
    pub fog: Vec<u8>,
    /// How bright each point is drawn, 0 to 100, if it is not the fog's value.
    /// Empty: it is.
    pub light: Vec<u8>,
    /// Player number or [`NOBODY`]. Empty: nobody owns anything.
    pub owner: Vec<u8>,
    /// Count this up whenever one of the lists changes; the view then looks
    /// for the changed rows. 0: it looks in every frame.
    pub version: u64,
}

impl Default for Land {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            heights: Vec::new(),
            height_step: grid::HEIGHT_STEP,
            rows: grid::Rows::default(),
            landscape: Vec::new(),
            fog: Vec::new(),
            light: Vec::new(),
            owner: Vec::new(),
            version: 0,
        }
    }
}

impl Land {
    /// Flat grass, for tests and as a start for adapters.
    pub fn new(width: u32, height: u32) -> Self {
        let count = width as usize * height as usize;
        Self {
            width,
            height,
            heights: vec![0; count],
            landscape: vec![Landscape::Grass; count],
            ..Self::default()
        }
    }

    pub fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32;
        inside.then(|| y as usize * self.width as usize + x as usize)
    }

    pub fn heights(&self) -> grid::Heights<'_> {
        grid::Heights {
            width: self.width,
            height: self.height,
            heights: &self.heights,
            step: self.height_step,
            rows: self.rows,
        }
    }

    /// What can be seen at a point, 0 to 100; nothing outside the map.
    pub fn fog(&self, x: i32, y: i32) -> u8 {
        match self.index(x, y) {
            None => UNEXPLORED,
            Some(_) if self.fog.is_empty() => VISIBLE,
            Some(i) => self.fog.get(i).copied().unwrap_or(UNEXPLORED).min(VISIBLE),
        }
    }

    /// How bright a point is drawn, 0 to 100.
    pub fn light(&self, x: i32, y: i32) -> u8 {
        match self.index(x, y).and_then(|i| self.light.get(i)) {
            Some(&light) => light.min(VISIBLE),
            None => self.fog(x, y),
        }
    }

    pub fn owner(&self, x: i32, y: i32) -> u8 {
        self.index(x, y).and_then(|i| self.owner.get(i).copied()).unwrap_or(NOBODY)
    }

    pub fn landscape(&self, x: i32, y: i32) -> Option<Landscape> {
        self.landscape.get(self.index(x, y)?).copied()
    }

    /// Border posts stand on the points of a player next to land that is not
    /// theirs, but not along water, swamp or snow, which nobody can own.
    pub fn is_border(&self, x: i32, y: i32) -> bool {
        let owner = self.owner(x, y);
        let free = |x, y| self.landscape(x, y).is_some_and(|l| !blocks(l));
        owner != NOBODY
            && free(x, y)
            && grid::neighbours(x, y)
                .iter()
                .any(|&(a, b)| free(a, b) && self.owner(a, b) != owner)
    }

    /// Whether all lists have the right length. Else nothing is drawn.
    pub fn is_valid(&self) -> bool {
        let count = self.width as usize * self.height as usize;
        let fits = |len: usize| len == 0 || len == count;
        self.width >= 2
            && self.height >= 2
            && self.heights.len() == count
            && self.landscape.len() == count
            && self.height_step.is_finite()
            && self.rows.0 > 0.0
            && fits(self.fog.len())
            && fits(self.light.len())
            && fits(self.owner.len())
    }
}

/// Nobody walks here.
pub fn blocks(landscape: Landscape) -> bool {
    use Landscape::*;
    is_water(landscape) || matches!(landscape, Snow | Snowborder | Moor | Moorborder)
}

/// The sea; rivers are not part of it.
pub fn is_water(landscape: Landscape) -> bool {
    use Landscape::*;
    matches!(landscape, Water1 | Water2 | Water3 | Water4 | Water5 | Water6 | Water7 | Water8)
}

/// The sea away from the shore, where it glitters.
pub fn is_deep(landscape: Landscape) -> bool {
    use Landscape::*;
    matches!(landscape, Water3 | Water4 | Water5 | Water6 | Water7 | Water8)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerView {
    pub color: [u8; 3],
    pub people: People,
    /// Posts stand on the borders of this player's land.
    pub posts: bool,
    /// Whose pictures the player's things have.
    pub looks: Lent,
}

impl PlayerView {
    /// The original colour of a player number.
    pub fn new(player: u8, people: People) -> Self {
        Self { color: ui::player_color(player), people, posts: true, looks: Lent::default() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuildingView {
    /// Comes back from picking.
    pub id: u32,
    pub x: u16,
    pub y: u16,
    pub kind: Building,
    /// See [`crate::look::BuildingInfo::own`].
    pub own: Option<crate::look::Own>,
    pub people: People,
    pub player: u8,
    /// 0 to 1: the first half is the frame, 1 is finished.
    pub progress: f32,
    /// The mill turns.
    pub working: bool,
    /// The flag is shown (somebody works or lives here).
    pub flag: bool,
    /// Progress of the cloud of smoke, 0 to 1.
    pub smoke: Option<f32>,
    /// Metal flows out of the smelter, 0 to 1.
    pub metal: Option<f32>,
    /// How full the bowl of a temple is, 0 to 1.
    pub bowl: Option<f32>,
    pub guards: Vec<GuardView>,
    pub selected: bool,
    /// How much of it still stands, 0 to 1: machines of war break it.
    pub soundness: f32,
}

impl BuildingView {
    /// A finished building with its flag.
    pub fn new(id: u32, x: u16, y: u16, kind: Building, people: People, player: u8) -> Self {
        Self {
            id,
            x,
            y,
            kind,
            own: None,
            people,
            player,
            progress: 1.0,
            working: false,
            flag: true,
            smoke: None,
            metal: None,
            bowl: None,
            guards: Vec::new(),
            selected: false,
            soundness: 1.0,
        }
    }
}

/// A soldier in a tower.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuardView {
    pub kind: Settler,
    /// Number of the place in the building's data: first those behind windows,
    /// then those on the roof.
    pub place: u8,
    /// The rest is for bowmen on the roof.
    pub action: Action,
    pub direction: Direction,
    pub progress: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettlerView {
    pub id: u32,
    /// Where it stands; walking: where it is going to.
    pub x: u16,
    pub y: u16,
    pub kind: Settler,
    pub people: People,
    pub player: u8,
    pub action: Action,
    pub direction: Direction,
    /// Carried or worked on.
    pub good: Good,
    /// How far the action is, 0 to 1; walking: from the point behind to `x, y`.
    pub progress: f32,
    /// Which foot is in front, changes with every point.
    pub right_step: bool,
    pub selected: bool,
    /// 0 to 1, shown above selected settlers.
    pub health: f32,
    pub spells: Vec<Spell>,
}

impl SettlerView {
    pub fn new(id: u32, x: u16, y: u16, kind: Settler, people: People, player: u8) -> Self {
        Self {
            id,
            x,
            y,
            kind,
            people,
            player,
            action: Action::NoAction,
            direction: Direction::SouthEast,
            good: Good::NoMaterial,
            progress: 0.0,
            right_step: false,
            selected: false,
            health: 1.0,
            spells: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShipView {
    pub id: u32,
    pub x: u16,
    pub y: u16,
    /// [`Settler::Ferry`] or [`Settler::CargoShip`].
    pub kind: Settler,
    pub people: People,
    pub player: u8,
    pub direction: Direction,
    /// Under way from the point behind to `x, y`: how far, 0 to 1.
    pub sailing: Option<f32>,
    /// On a ferry; at most seven are shown.
    pub passengers: Vec<(Settler, People)>,
    /// On a cargo ship; at most three stacks are shown.
    pub cargo: Vec<(Good, u8)>,
    pub selected: bool,
    pub health: f32,
}

/// A ship being built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipSiteView {
    pub x: u16,
    pub y: u16,
    pub kind: Settler,
    pub people: People,
    pub player: u8,
    pub direction: Direction,
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackView {
    pub x: u16,
    pub y: u16,
    pub good: Good,
    /// 1 to 8.
    pub count: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NatureView {
    pub x: u16,
    pub y: u16,
    pub what: NatureInfo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockView {
    pub x: u16,
    pub y: u16,
    pub player: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotView {
    pub from: (u16, u16),
    pub to: (u16, u16),
    pub kind: ShotKind,
    pub direction: Direction,
    /// 1: it has landed.
    pub progress: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectView {
    pub x: u16,
    pub y: u16,
    pub what: crate::look::EffectInfo,
    pub progress: f32,
    /// For the soul of a settler.
    pub player: u8,
}

/// Everything drawn only for the person playing.
#[derive(Debug, Clone, Default)]
pub struct Marks {
    /// Centre and radius of a work area.
    pub work_area: Option<(u16, u16, f32)>,
    /// Work areas of many buildings at once: only their edges.
    pub work_areas: Vec<(u16, u16, f32)>,
    /// Places where the chosen building fits, and how much digging it needs
    /// there: 0 nothing, 1 very much.
    pub construction: Vec<(u16, u16, f32)>,
    /// Posts around a building site, and signs in the middle of sites.
    pub site_posts: Vec<(u16, u16)>,
    pub site_signs: Vec<(u16, u16)>,
    /// Good places for the chosen building, shown as dark houses.
    pub suggested: Vec<Placement>,
    /// The building under the pointer.
    pub placement: Option<Placement>,
    /// Where settlers were sent, and how long ago: 0 now, 1 gone.
    pub move_targets: Vec<(u16, u16, f32)>,
    /// Place the view jumped to, likewise.
    pub go_to: Option<(u16, u16, f32)>,
    /// Rectangle drawn with the pointer: two corners in pixels of the picture.
    pub selection: Option<[[f32; 2]; 2]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub x: u16,
    pub y: u16,
    pub kind: Building,
    pub people: People,
    pub player: u8,
    /// Else it is drawn in red.
    pub fits: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn borders_stand_between_owners() {
        let mut land = Land::new(8, 8);
        assert!(!land.is_border(3, 3));
        land.owner = (0..64).map(|i| if i % 8 < 4 { 1 } else { NOBODY }).collect();
        assert!(land.is_border(3, 3));
        assert!(!land.is_border(4, 3), "nobody's land has no posts");
        assert!(!land.is_border(1, 3));
        for y in 0..8 {
            for x in 4..8 {
                land.landscape[y * 8 + x] = Landscape::Water1;
            }
        }
        assert!(!land.is_border(3, 3), "no posts along the shore");
    }

    #[test]
    fn fog_is_optional() {
        let mut land = Land::new(4, 4);
        assert!(land.is_valid());
        assert_eq!((land.fog(1, 1), land.fog(-1, 1), land.fog(4, 1)), (100, 0, 0));
        land.fog = vec![200; 16];
        assert_eq!(land.fog(1, 1), 100);
        land.fog.pop();
        assert!(!land.is_valid());
    }
}
