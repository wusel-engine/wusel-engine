// SPDX-License-Identifier: GPL-3.0-or-later

//! What things look like. The view of a Settlers II match knows the rules'
//! things (a woodcutter's hut, a carrier with a board, a tree) and where they
//! are, but not one picture: it asks a [`Look`]. [`crate::s2look::S2Look`]
//! answers with the pictures of The Settlers II; a look with the pictures of
//! another game can stand in front of it.
//!
//! # How the view uses a look
//!
//! 1. For every visible thing it calls the method for that kind of thing, for
//!    example [`Look::building`], in every frame.
//! 2. The look pushes the [`Part`]s the thing is made of into [`Parts`], in
//!    drawing order (shadows first), and returns `true`. A part names a
//!    picture by a [`PictureId`] that only this look understands.
//! 3. The first time an id comes up, the view calls [`Look::image`] and keeps
//!    the picture on the graphics card. Ids must stay valid and must always
//!    mean the same picture.
//! 4. `false` means "I have nothing for this": the view asks the next look in
//!    its list ([`Looks`]). What was pushed before is thrown away. All methods
//!    have a default that answers so; a look starts with one method and grows.
//!
//! # Sizes
//!
//! All positions are in **land pixels**: the pixels of the original Settlers II
//! picture, in which a node is 56 wide and a row 28 high
//! ([`wusel_formats_s2::terrain::TRIANGLE_WIDTH`]). x goes right, y down. A
//! thing's own point is `[0, 0]`: the node it stands on, on the ground.
//!
//! A look with larger pictures sets [`Parts::scale`] first: how many land
//! pixels one picture pixel covers. With 0.5 the pictures appear at half their
//! size while the land is shown 1:1, and at their own size when the land is
//! enlarged twice. The scale may be different in every call, so every building
//! can be fitted by itself. [`Look::native_zoom`] tells the enlargement of the
//! land at which the look is at its best.
//!
//! # Time
//!
//! Two kinds of animation exist:
//! - **Loops** (trees, flags, fire, smoke) run by [`Moment::time`]. The look
//!   knows how many frames and how long they are: [`Moment::frame`].
//! - **Actions** (walking, chopping a tree, baking bread) follow the rules: the
//!   view passes a [`Progress`] or a walking cycle, and the look spreads as many
//!   frames over it as it has. An action never ends early or late.

use std::sync::Arc;
use wusel_formats_s2::content::{Building, Good, Job, MapPicture, Nation};
use wusel_formats_s2::map::Resource;

pub use wusel_drawings::Kind as Own;
use wusel_drawings::folk;
use wusel_drawings::wares::Ware;
pub use wusel_formats_s2::bob::Direction;
pub use wusel_gpu::fine::InFiles;

/// A picture of a look; the number means whatever the look wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PictureId(pub u64);

/// A decoded picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// The pixel (from the top left corner) that lies on the part's position.
    pub origin: [i32; 2],
    /// Red, green, blue, alpha per pixel (sRGB, alpha not premultiplied). For a
    /// shadow only alpha counts: how dark the ground becomes, 64 in Settlers II.
    pub rgba: Vec<u8>,
    /// A second picture of the same size, drawn over the first after
    /// multiplying it with the player's colour: white gives the pure colour,
    /// grey a darker one, alpha 0 leaves the first picture visible.
    pub player: Option<Vec<u8>>,
}

/// One picture of a thing. Built by [`Parts::push`] and the setters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub picture: PictureId,
    /// Darkens what is below instead of covering it.
    pub shadow: bool,
    /// Where the picture's origin goes, in land pixels from the thing's point.
    pub at: [f32; 2],
    /// Land pixels per picture pixel.
    pub scale: f32,
    /// How much of the picture is visible, from its lower edge up (0-1): walls
    /// that grow.
    pub visible: f32,
    /// 1 is opaque.
    pub alpha: f32,
    /// Multiplied with the picture, white changes nothing.
    pub tint: [u8; 3],
    /// Colour for the player's parts instead of the owner's.
    pub player_color: Option<[u8; 3]>,
}

impl Part {
    /// Moves the part; in picture pixels, so times the scale.
    pub fn at(&mut self, x: f32, y: f32) -> &mut Self {
        self.at = [x * self.scale, y * self.scale];
        self
    }

    pub fn visible(&mut self, fraction: f32) -> &mut Self {
        self.visible = fraction.clamp(0.0, 1.0);
        self
    }

    pub fn alpha(&mut self, alpha: f32) -> &mut Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }

    pub fn tint(&mut self, color: [u8; 3]) -> &mut Self {
        self.tint = color;
        self
    }

    pub fn player_color(&mut self, color: [u8; 3]) -> &mut Self {
        self.player_color = Some(color);
        self
    }
}

/// The parts of one thing in drawing order.
#[derive(Debug, Clone)]
pub struct Parts {
    pub list: Vec<Part>,
    /// Land pixels per picture pixel for the parts pushed from now on. 1 at
    /// the beginning of every call.
    pub scale: f32,
}

impl Default for Parts {
    fn default() -> Self {
        Self { list: Vec::new(), scale: 1.0 }
    }
}

impl Parts {
    pub fn clear(&mut self) {
        self.list.clear();
        self.scale = 1.0;
    }

    /// Adds a picture at the thing's point.
    pub fn push(&mut self, picture: PictureId) -> &mut Part {
        self.add(picture, false)
    }

    /// Adds a shadow. Push it before the picture it belongs to, else it falls
    /// on that picture too.
    pub fn shadow(&mut self, picture: PictureId) -> &mut Part {
        self.add(picture, true)
    }

    fn add(&mut self, picture: PictureId, shadow: bool) -> &mut Part {
        self.list.push(Part {
            picture,
            shadow,
            at: [0.0; 2],
            scale: self.scale,
            visible: 1.0,
            alpha: 1.0,
            tint: [255; 3],
            player_color: None,
        });
        let last = self.list.len() - 1;
        &mut self.list[last]
    }
}

/// When and where something is drawn, for loops.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Moment {
    /// Milliseconds of game time. Stands still for things under the fog.
    pub time: u32,
    /// The node of the thing, so that not all trees sway in step.
    pub x: u16,
    pub y: u16,
}

impl Moment {
    /// Which of `frames` is due when all of them together take `length`
    /// milliseconds; `shift` frames ahead.
    pub fn frame(&self, frames: u32, length: u32, shift: u32) -> u32 {
        let (frames, length) = (frames.max(1), length.max(1));
        let now = (self.time % length) as u64 * frames as u64 / length as u64;
        ((now + shift as u64) % frames as u64) as u32
    }
}

/// How far an action is, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Progress {
    pub done: u32,
    pub length: u32,
}

impl Progress {
    pub fn new(done: u32, length: u32) -> Self {
        Self { done, length }
    }

    /// Which of `steps` is due: 0 to `steps - 1`.
    pub fn step(self, steps: u32) -> u32 {
        let step = self.done as u64 * steps as u64 / self.length.max(1) as u64;
        step.min(steps.saturating_sub(1) as u64) as u32
    }

    /// 0 at the start, 1 at the end.
    pub fn fraction(self) -> f32 {
        (self.done as f32 / self.length.max(1) as f32).min(1.0)
    }
}

/// Kinds of things for which a look can be chosen separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    /// With flags, border stones and fire.
    Buildings,
    /// With donkeys, boats and ships.
    Settlers,
    Goods,
    /// Trees, stones, fields, animals, signs, ruins.
    Nature,
    Ground,
    /// Building help, cursor, road planning.
    Marks,
}

impl Group {
    pub const ALL: [Self; 6] = [
        Self::Buildings,
        Self::Settlers,
        Self::Goods,
        Self::Nature,
        Self::Ground,
        Self::Marks,
    ];
}

/// A people of the match, which can have looks of its own ([`Looks::prefer_for`]). The nations of
/// Settlers II have their numbers; matches of other games number their peoples as they like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Folk(pub u8);

impl From<Nation> for Folk {
    fn from(nation: Nation) -> Self {
        Self(nation as u8)
    }
}

/// The look that is asked first about the things of one people, by [`Group`]: its number in
/// [`Looks`]. `None`: as for everybody. So each people can look like another one.
pub type Lent = [Option<u8>; Group::ALL.len()];

/// So many peoples can have looks of their own.
pub const FOLKS: usize = 16;

/// How far a building is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The ground is being levelled: only a sign.
    Levelling,
    /// Being built.
    Construction {
        /// Goods lying on the site.
        boards: u8,
        stones: u8,
        /// Percent of the wooden frame. It comes first,
        frame: u8,
        /// then the finished building grows over it, percent.
        walls: u8,
    },
    Finished,
    /// A headquarters that is only a tent, as in some missions.
    Tent,
}

/// How near the border is to a military building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderDistance {
    Far,
    Middle,
    Near,
    /// Can be attacked from the sea.
    Harbor,
}

/// Goods and the builder that wait at a harbour for an expedition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Expedition {
    pub boards: u8,
    pub stones: u8,
    pub builder: bool,
}

/// What the catapult on its house does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Catapult {
    Resting,
    /// Turns by `steps` of 60 degrees (negative: to the left) to its target.
    Aiming { steps: i8, progress: Progress },
    /// Swings after the shot and turns back.
    Returning { steps: i8, progress: Progress },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildingInfo {
    pub kind: Building,
    /// A building that the game does not have: shown by a drawing of our own if there is one in
    /// the manner of the nation, else `kind` stands in for it.
    pub own: Option<Own>,
    pub nation: Nation,
    /// Who built it.
    pub folk: Folk,
    /// Lies before the door: it tells a house that stands in for another one from what it is
    /// itself. Not before a drawing of ours that is only for this building.
    pub heap: [Option<Good>; 3],
    pub stage: Stage,
    /// Somebody goes in or out.
    pub door_open: bool,
    /// The player stopped the production (or the delivery of coins).
    pub stopped: bool,
    /// The worker has moved in.
    pub staffed: bool,
    /// The worker is at work in or at the house. Whoever works out in the land
    /// (woodcutter, farmer) is a [`SettlerInfo`] instead.
    pub work: Option<Progress>,
    /// Percent: number of pigs and donkeys to be seen.
    pub productivity: u8,
    /// Soldiers inside, for the flags on military buildings.
    pub soldiers: u8,
    /// Only military buildings have one, and not before they are occupied.
    pub border: Option<BorderDistance>,
    /// One flag tells all of that, as in Settlers I: it hangs the higher, the more knights are
    /// inside, and its cross is the thicker, the nearer the enemy is.
    pub one_flag: bool,
    pub catapult: Catapult,
    pub expedition: Option<Expedition>,
    /// Where the building's flag is, in land pixels from the building's node;
    /// for goods beside the way to the door. The view fills it in.
    pub flag: [f32; 2],
}

impl BuildingInfo {
    /// A finished building with nobody in it.
    pub fn new(kind: Building, nation: Nation) -> Self {
        Self {
            kind,
            own: None,
            nation,
            folk: nation.into(),
            heap: [None; 3],
            stage: Stage::Finished,
            door_open: false,
            stopped: false,
            staffed: false,
            work: None,
            productivity: 0,
            soldiers: 0,
            border: None,
            one_flag: false,
            catapult: Catapult::Resting,
            expedition: None,
            flag: [28.0, 28.0],
        }
    }
}

/// Where people go in and out, and where the builder and his goods are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Door {
    /// On the straight line from the building's node to its flag, `y` land
    /// pixels below the node. The look of Settlers II does it so: then the way
    /// always leads exactly to the flag, whatever the slope.
    OnWay { y: f32 },
    /// At a fixed place, in land pixels from the building's node. People walk
    /// straight from there to the flag.
    At([f32; 2]),
}

impl Door {
    /// The door's place, for a flag at `flag` (both from the building's node).
    pub fn place(self, flag: [f32; 2]) -> [f32; 2] {
        match self {
            Self::OnWay { y } if flag[1].abs() >= 1.0 => [(y * flag[0] / flag[1]).trunc(), y],
            Self::OnWay { y } => [0.0, y],
            Self::At(p) => p,
        }
    }
}

/// Who a settler is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Person {
    /// By profession; soldiers are [`Job::Private`] to [`Job::General`].
    Worker(Job),
    /// Carrier on a road or helper of a warehouse. One in two is fat.
    Carrier { fat: bool },
    /// Pack donkey with its basket.
    Donkey,
    /// Carrier rowing on a waterway.
    Boat,
}

/// Work outside of a building.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Woodcutter: steps aside, chops, waits for the tree to fall, steps back.
    Chop,
    /// Stonemason at a rock.
    Quarry,
    /// Forester plants a tree.
    Plant,
    /// Farmer.
    Sow,
    Harvest,
    /// Fisher, towards the water in the settler's direction.
    Fish { caught: bool },
    /// Hunter, towards the animal in the settler's direction.
    Shoot,
    /// Hunter at the dead animal.
    Gut,
    /// Geologist.
    Dig,
    Cheer,
    /// Planer levels a building site.
    Level,
    /// Builder. `side`: stands left (-1) of the building's middle, in front of
    /// it (0) or right (1).
    Build { side: i8 },
    /// Shipwright at a ship's hull.
    BuildShip,
}

/// Sword fight at a node. The two fighters are two settlers on the same node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fight {
    /// The first moment: both step apart from the middle.
    StepApart,
    Attack,
    /// Three ways to parry, 0-2.
    Parry(u8),
    /// Is hit, by a soldier of this rank (0-4).
    Hit { by: u8 },
    Die,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pose {
    Stand,
    /// `cycle` counts walking cycles (two steps each) since the last node; only
    /// the part after the point matters for the picture. A flat way between two
    /// nodes takes two cycles, a steep one up to six.
    Walk { cycle: f32 },
    /// A bored carrier: reads, plays, blows bubbles. `number` chooses what.
    Idle { number: u32, progress: Progress },
    Work(Work, Progress),
    /// `left`: the fighter on the left side, who looks to the right.
    Fight { left: bool, act: Fight, progress: Progress },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SettlerInfo {
    pub person: Person,
    pub nation: Nation,
    pub carrying: Option<Good>,
    pub direction: Direction,
    pub pose: Pose,
    /// A soldier in armour (an addon) has a sign over his head.
    pub armored: bool,
    /// We have drawn somebody like that for The Settlers II, which does not know this trade. Its
    /// look shows him so; in other looks, and at work that we have not drawn, he is `person`.
    pub clothes: Option<Clothes>,
    /// Instead of `carrying`: a ware of Widelands that The Settlers II does not know and we have
    /// drawn. A look that shows it says so in [`Look::foreign_good`].
    pub load: Option<Ware>,
}

/// See [`wusel_drawings::folk`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clothes {
    /// `tool`: his hands are free for it.
    Trade { trade: folk::Trade, tool: bool },
    /// Another pack animal than the donkey.
    Beast(folk::Beast),
    /// Somebody at work in the land, whatever his `pose` says to other looks: the number of what
    /// he does in [`folk::Work::all`], and the step. `mirrored`: he works to his other side, on
    /// the right of the picture.
    Busy { work: u8, step: u8, mirrored: bool },
}

/// Where a good is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoodPlace {
    /// Lies at a flag; also for piles elsewhere on the ground.
    Ground,
    /// In windows.
    Icon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagKind {
    Normal,
    /// On a road for donkeys.
    Large,
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TreePhase {
    /// Sways in the wind.
    Grown,
    /// `size` 0-2; the progress towards the next size, if it is just growing.
    Young { size: u8, growing: Option<Progress> },
    /// Was cut and falls over.
    Falling(Progress),
    /// Lies on the ground until it is gone.
    Lying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Species {
    PolarBear,
    WhiteRabbit,
    GreyRabbit,
    Fox,
    Stag,
    Deer,
    Duck,
    Sheep,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimalPose {
    Stand,
    /// As in [`Pose::Walk`].
    Walk { cycle: f32 },
    /// Shot by a hunter.
    Dead,
}

/// What a ship does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShipInfo {
    pub nation: Nation,
    pub direction: Direction,
    /// Sails set.
    pub sailing: bool,
    /// Goods or people on deck.
    pub loaded: bool,
    /// A second, white flag.
    pub expedition: bool,
}

/// The first number of a [`NatureInfo::Tree`] that Settlers II has nothing of, for whoever shows the land in a way of
/// their own: ironwood, rubber and balsa from Widelands.
pub const RARE_TREES: u8 = 9;

/// Things of the land and everything that belongs to nobody.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NatureInfo {
    /// `kind` 0-8, see [`wusel_formats_s2::content::tree`]: the same number is
    /// another plant in each landscape.
    Tree { kind: u8, phase: TreePhase },
    /// Rock to be quarried: `kind` 0-1, `size` 0 (little left) to 5.
    Granite { kind: u8, size: u8 },
    /// Corn: `kind` 0-1, `size` 0 to 3 (ripe).
    Grain { kind: u8, size: u8, growing: Option<Progress> },
    /// A harvested field disappears.
    GrainWithering { kind: u8, size: u8, progress: Progress },
    /// Vines, an addon: `kind` 0-1, `size` 0 to 3 (ripe).
    Vine { kind: u8, size: u8, growing: Option<Progress> },
    VineWithering { kind: u8, size: u8, progress: Progress },
    /// What the harvest leaves of them.
    CutVine { kind: u8 },
    /// A charburner's pile, an addon.
    Pile(PileInfo),
    /// Where a pile has been.
    Ashes,
    /// Mushrooms, wrecks, ruins, gateways and so on.
    Decoration(MapPicture),
    /// The geologist's sign; amount 0-7. `None`: nothing found. `fading`: it
    /// disappears.
    Sign { found: Option<(Resource, u8)>, fading: Option<Progress> },
    /// `fading`: a dead animal disappears.
    Animal { species: Species, direction: Direction, pose: AnimalPose, fading: Option<Progress> },
    /// Bones of a soldier or an animal, `kind` 0-1.
    Skeleton { kind: u8 },
    /// Something of another game that we have drawn in the manner of this one, and how far it has
    /// grown. Only the look of The Settlers II shows it.
    Drawn(wusel_drawings::land::Thing, u8),
}

/// How far a charburner's pile is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PileInfo {
    /// The wood is piled up, percent.
    Wood(u8),
    /// It gets its cover of earth, percent.
    Cover(u8),
    Smouldering,
    /// The cover comes off: 0-5.
    Uncovering(u8),
    /// The coal is taken away: 0-5.
    Harvest(u8),
}

/// Fire where a building stood, then rubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FireInfo {
    /// Of a house or castle, not a hut or mine.
    pub large: bool,
    pub progress: Progress,
}

/// A stone thrown by a catapult.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShotInfo {
    /// `shadow` on the ground is asked for separately from the stone in the air.
    Flying { shadow: bool, flight: Progress },
    Bursting(Progress),
}

/// Symbols drawn over the land for the person playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkInfo {
    /// Building help: what fits here.
    Site(Site),
    /// The pointer's node: what fits here, or nothing.
    Cursor(Option<Site>),
    Selected,
    /// End of the road being planned.
    RoadEnd,
    /// Possible next point of the road: 0 flat, 1-3 ever steeper up, -1 to -3
    /// down.
    RoadNext(i8),
    /// The last point again, to take it back.
    RoadBack,
    /// A point on the edge of a building's range.
    Range,
    /// Over a mark of the building help: a military building may stand here.
    Military,
    /// Over an enemy's house: soldiers can attack it.
    Target,
    /// Over the head of a soldier in armour.
    Armor,
    /// The first game: the road cannot go there.
    RoadBlocked,
    /// The first game: beside the place the player has chosen.
    Beside,
    /// Only what the match's own game has for it ([`crate::scene::Mark::other`]).
    Own,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Flag,
    Hut,
    House,
    Castle,
    Mine,
    Harbor,
}

/// A rectangle of a [`Ground`]'s picture in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// How a terrain's texture lies on the land.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mapping {
    /// Every triangle shows the same part of the picture, as in Settlers II.
    /// Corners in pixels of the ground's picture: tip, left, right.
    Triangles { upright: [[f32; 2]; 3], upside_down: [[f32; 2]; 3] },
    /// The area is laid over the land again and again; one of its pixels
    /// covers `scale` land pixels. The view stretches it slightly so that a
    /// whole number fits around the map.
    Repeat { area: Area, scale: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundTexture {
    /// The terrain's number in map files.
    pub terrain: u8,
    pub mapping: Mapping,
    /// Strip drawn over the seam to the neighbours in `edge_over`: its
    /// upper edge lies on the seam, its lower edge points to the middle of the
    /// neighbour's triangle. Transparent pixels show the neighbour.
    pub edge: Option<Area>,
    /// The terrains that the strip is drawn over: bit n for number n.
    pub edge_over: u64,
    /// The colour of shadows on it: the water of The Settlers II becomes blue
    /// there, not darker. `None`: shadows make it darker.
    pub shadow: Option<[u8; 3]>,
    /// Slopes do not make it brighter or darker, as the water of The Settlers II.
    pub even_light: bool,
    /// For the small map.
    pub minimap: [u8; 3],
}

/// The pixels of a [`Ground`].
#[derive(Debug, Clone, PartialEq)]
pub enum GroundPixels {
    /// Palette numbers; 0 is transparent in edges and roads.
    Indexed {
        pixels: Vec<u8>,
        /// One palette per step of the animated water and lava. All steps
        /// together take [`Ground::length`] milliseconds.
        palettes: Vec<[[u8; 3]; 256]>,
        /// The original's light: `shades[brightness * 256 + color]` is the
        /// colour to draw; brightness 64 changes nothing, 0 is dark, 128
        /// bright. Without it the view multiplies.
        shades: Option<Vec<u8>>,
    },
    /// Pictures with 4 bytes per pixel, one for each step of the animation,
    /// all of the same size.
    Rgba(Vec<Vec<u8>>),
}

/// Everything about the ground of one landscape in one picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub width: u32,
    pub height: u32,
    pub pixels: GroundPixels,
    /// Milliseconds that one round of the animation takes.
    pub length: u32,
    pub terrains: Vec<GroundTexture>,
    /// Strips along a way from one node to the next: normal, for donkeys,
    /// waterway, normal in the mountains. The upper edge is on the right of the
    /// way (to the south of a road to the east).
    pub roads: [Area; 4],
    /// Width of a road in land pixels.
    pub road_width: f32,
    /// The ground of Settlers I. Then of all above only the terrains' colours on the small map
    /// count.
    pub masked: Option<Masked>,
}

/// A picture of the ground of Settlers I.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// Its top left corner from the point it belongs to.
    pub at: [i32; 2],
    /// One byte per pixel for masks, 0 is outside; for waves red, green, blue, alpha.
    pub pixels: Vec<u8>,
}

/// Every triangle is a mask with ragged edges, chosen by its slopes, over one of the pictures
/// of its ground, which differ in light.
#[derive(Debug, Clone, PartialEq)]
pub struct Masked {
    /// 81 for triangles that stand on their base (hanging on the tip), 81 for those that stand
    /// on their tip, 27 for roads (9 to the east, 9 to the south-east, 9 to the south-west).
    /// Within them by slope: how much higher the tip is than the left corner (upside down:
    /// lower), from -4 to 4, plus nine times the same for the right one; for roads how much
    /// lower the neighbour is.
    pub masks: Vec<Mask>,
    /// Pictures of the ground as red, green, blue, alpha.
    pub grounds: Vec<Vec<u8>>,
    /// Width and height of all of them.
    pub size: [u32; 2],
    /// For each of the sixteen kinds of ground the picture under each mask; 255 is none. For
    /// roads the kind is that of the ground below them, 0 is water.
    pub choice: Vec<u8>,
    /// Sixteen pictures of the water, one after another.
    pub waves: Vec<Mask>,
    /// The colour of each kind on the small map, by its slope to the right from -8 to 8.
    pub small: Vec<[[u8; 3]; 17]>,
}

/// See the module's documentation. A look is made for one landscape, since most
/// games have winter pictures of their buildings.
pub trait Look: Send + Sync {
    /// For messages and settings.
    fn name(&self) -> &str;

    /// The picture behind an id that this look has pushed. `None`: it does not
    /// exist (some of the original's shadows are missing); nothing is drawn.
    fn image(&self, picture: PictureId) -> Option<Image>;

    /// Looks with the same number here have the same pictures behind the same ids (several
    /// tribes from the same files): each is on the graphics card only once. `None`: nobody
    /// else knows the ids of this look.
    fn files(&self) -> Option<usize> {
        None
    }

    /// Which picture of the game's files is shown as it lies there, or its shadow, which is a
    /// part of the same picture. There may be a finer one of it
    /// ([`crate::view::View::set_finer`]).
    fn in_files(&self, _picture: PictureId) -> Option<InFiles> {
        None
    }

    /// The enlargement of the land at which this look's pictures appear in
    /// their own size.
    fn native_zoom(&self) -> f32 {
        1.0
    }

    /// A building with everything that belongs to it: goods on the building
    /// site, open door, workers at the house, sails, smoke, pigs, flags of the
    /// soldiers, the sign for stopped production.
    fn building(&self, _what: &BuildingInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    /// The door that belongs to the pictures of [`Self::building`]. Only asked
    /// if this look draws the building.
    fn door(&self, _kind: Building, _nation: Nation) -> Door {
        Door::OnWay { y: 8.0 }
    }

    /// The same with more knowledge. Asked first.
    fn door_of(&self, what: &BuildingInfo) -> Door {
        self.door(what.kind, what.nation)
    }

    /// Whether [`Self::building`] shows [`BuildingInfo::own`], not the building that stands in.
    fn has_own(&self, _what: &BuildingInfo) -> bool {
        false
    }

    fn fire(&self, _what: &FireInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    fn flag(&self, _kind: FlagKind, _nation: Nation, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    /// Where the goods lie at the flags of [`Self::flag`]: the first is the
    /// first to be fetched and is drawn last.
    fn goods_at_flag(&self) -> [[f32; 2]; 8] {
        [
            [0.0, 0.0],
            [-4.0, 0.0],
            [3.0, -1.0],
            [-7.0, -1.0],
            [6.0, -2.0],
            [-10.0, -2.0],
            [9.0, -5.0],
            [-13.0, -5.0],
        ]
    }

    fn border_stone(&self, _nation: Nation, _out: &mut Parts) -> bool {
        false
    }

    /// The same with more knowledge: the number of the ground and how much higher the next node
    /// is. Asked first.
    fn border_post(&self, _ground: u8, _climb: i32, _out: &mut Parts) -> bool {
        false
    }

    /// A settler with its shadow and what it carries, at its point. The view
    /// moves it between the nodes.
    fn settler(&self, _what: &SettlerInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    fn ship(&self, _what: &ShipInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    /// A ship being built on the shore, percent.
    fn ship_site(&self, _percent: u8, _out: &mut Parts) -> bool {
        false
    }

    fn good(&self, _good: Good, _place: GoodPlace, _out: &mut Parts) -> bool {
        false
    }

    /// A ware of Widelands that The Settlers II does not know. Whoever draws it here also draws it
    /// with those who carry it, [`SettlerInfo::load`].
    fn foreign_good(&self, _ware: Ware, _place: GoodPlace, _out: &mut Parts) -> bool {
        false
    }

    fn nature(&self, _what: &NatureInfo, _at: Moment, _out: &mut Parts) -> bool {
        false
    }

    fn shot(&self, _what: &ShotInfo, _out: &mut Parts) -> bool {
        false
    }

    fn mark(&self, _what: MarkInfo, _out: &mut Parts) -> bool {
        false
    }

    /// Something as the match's own game shows it, if that is not Settlers II: only the look with
    /// the pictures of that game knows what they mean, see [`crate::scene::Foreign`].
    fn other(&self, _parts: &[Part], _out: &mut Parts) -> bool {
        false
    }

    /// Asked once. All terrains come from the same look, so a look without one
    /// of them should return a texture of a similar one.
    fn ground(&self) -> Option<Ground> {
        None
    }
}

/// The looks a view may use and in which order, for each [`Group`] separately.
#[derive(Clone)]
pub struct Looks {
    looks: Vec<Arc<dyn Look>>,
    /// For each the first one with the same pictures, see [`Look::files`].
    kin: Vec<usize>,
    order: [Vec<usize>; Group::ALL.len()],
    /// What each people has of its own.
    lent: [Lent; FOLKS],
}

impl Looks {
    /// The first look is asked first, for everything. The last one should be
    /// [`crate::s2look::S2Look`], which has an answer to every question.
    pub fn new(looks: Vec<Box<dyn Look>>) -> Self {
        let mut all = Self {
            looks: Vec::new(),
            kin: Vec::new(),
            order: Default::default(),
            lent: Default::default(),
        };
        for look in looks {
            all.add(look);
        }
        all
    }

    /// One more look, asked last. Its number is returned; those of the others stay.
    pub fn add(&mut self, look: Box<dyn Look>) -> usize {
        self.share(look.into())
    }

    /// The same for one that others use, too.
    pub fn share(&mut self, look: Arc<dyn Look>) -> usize {
        let number = self.lend(look);
        self.order.iter_mut().for_each(|order| order.push(number));
        number
    }

    /// One that is asked only where [`Self::prefer`] or [`Self::prefer_for`] says so.
    pub fn lend(&mut self, look: Arc<dyn Look>) -> usize {
        let files = look.files();
        let same = self.looks.iter().position(|l| files.is_some() && l.files() == files);
        let number = self.looks.len();
        self.looks.push(look);
        self.kin.push(same.unwrap_or(number));
        number
    }

    pub fn len(&self) -> usize {
        self.looks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.looks.is_empty()
    }

    pub fn get(&self, look: usize) -> &dyn Look {
        &*self.looks[look]
    }

    pub(crate) fn all(&self) -> &[Arc<dyn Look>] {
        &self.looks
    }

    /// The number under which the pictures of a look are kept.
    pub(crate) fn kin(&self, look: usize) -> usize {
        self.kin[look]
    }

    /// Everybody is asked in the same order.
    pub fn is_like(&self, other: &Looks) -> bool {
        self.order == other.order && self.lent == other.lent
    }

    /// The things of this people: asks `look` first for this group, then the others as for
    /// everybody. `None`: as for everybody.
    pub fn prefer_for(&mut self, folk: impl Into<Folk>, group: Group, look: Option<usize>) {
        let look = look.filter(|&l| l < self.looks.len()).and_then(|l| u8::try_from(l).ok());
        if let Some(lent) = self.lent.get_mut(usize::from(folk.into().0)) {
            lent[group as usize] = look;
        }
    }

    /// Asks `look` first for things of this group, then the others as before.
    pub fn prefer(&mut self, group: Group, look: usize) {
        if look < self.looks.len() {
            let order = &mut self.order[group as usize];
            order.retain(|&l| l != look);
            order.insert(0, look);
        }
    }

    /// Asks the looks of a group one after another. Returns which one answered;
    /// its parts are in `out`.
    pub fn ask(
        &self,
        group: Group,
        out: &mut Parts,
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<usize> {
        self.ask_for(None, group, out, question)
    }

    /// The same, but about something that belongs to a people ([`Self::prefer_for`]).
    pub fn ask_for(
        &self,
        folk: Option<Folk>,
        group: Group,
        out: &mut Parts,
        question: impl Fn(&dyn Look, &mut Parts) -> bool,
    ) -> Option<usize> {
        let first = folk.and_then(|f| self.lent.get(usize::from(f.0))?[group as usize]).map(usize::from);
        for i in first.into_iter().chain(self.order[group as usize].iter().copied()) {
            out.clear();
            if question(&*self.looks[i], out) {
                return Some(i);
            }
        }
        out.clear();
        None
    }

    /// The ground of the first look that has one.
    pub fn ground(&self) -> Option<Ground> {
        self.grounds().find_map(|i| self.looks[i].ground())
    }

    /// The looks in the order in which they are asked for a ground.
    pub(crate) fn grounds(&self) -> impl Iterator<Item = usize> {
        self.order[Group::Ground as usize].iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws goods as picture `n`, but only iron ones if `picky`.
    struct Test {
        n: u64,
        picky: bool,
    }

    impl Look for Test {
        fn name(&self) -> &str {
            "test"
        }

        fn image(&self, _: PictureId) -> Option<Image> {
            None
        }

        fn files(&self) -> Option<usize> {
            Some(self.n as usize % 10)
        }

        fn good(&self, good: Good, _: GoodPlace, out: &mut Parts) -> bool {
            out.scale = 0.5;
            out.push(PictureId(self.n)).at(4.0, 2.0);
            !self.picky || good == Good::Iron
        }
    }

    #[test]
    fn falls_back_to_the_next_look() {
        let test = |n, picky| Box::new(Test { n, picky }) as Box<dyn Look>;
        let mut looks = Looks::new(vec![test(1, true), test(2, false)]);
        let mut out = Parts::default();
        let mut ask = |looks: &Looks, good| {
            let who = looks.ask(Group::Goods, &mut out, |l, o| l.good(good, GoodPlace::Icon, o));
            assert_eq!(out.list.len(), 1);
            assert_eq!(out.list[0].at, [2.0, 1.0]);
            (who, out.list[0].picture.0)
        };
        assert_eq!(ask(&looks, Good::Iron), (Some(0), 1));
        assert_eq!(ask(&looks, Good::Beer), (Some(1), 2));
        looks.prefer(Group::Goods, 1);
        assert_eq!(ask(&looks, Good::Iron), (Some(1), 2));
        // one that comes later is asked last until it is preferred
        assert_eq!(looks.add(test(3, false)), 2);
        assert_eq!(ask(&looks, Good::Beer), (Some(1), 2));
        looks.prefer(Group::Goods, 2);
        assert_eq!(ask(&looks, Good::Beer), (Some(2), 3));
        looks.prefer(Group::Goods, 0);
        assert_eq!(ask(&looks, Good::Iron), (Some(0), 1));
        // one nation has its own
        let lent = looks.lend(Arc::from(test(13, true)));
        assert_eq!((lent, looks.kin(lent)), (3, 2), "it has the files of the third");
        assert!(looks.order.iter().all(|o| !o.contains(&lent)));
        let before = looks.clone();
        looks.prefer_for(Nation::Vikings, Group::Goods, Some(lent));
        assert!(!looks.is_like(&before));
        let mut out = Parts::default();
        let mut of = |nation: Option<Nation>, good| {
            let folk = nation.map(Folk::from);
            looks.ask_for(folk, Group::Goods, &mut out, |l, o| l.good(good, GoodPlace::Icon, o))
        };
        assert_eq!(of(Some(Nation::Vikings), Good::Iron), Some(lent));
        assert_eq!(of(Some(Nation::Vikings), Good::Beer), Some(2), "it has no beer");
        assert_eq!([of(Some(Nation::Romans), Good::Iron), of(None, Good::Iron)], [Some(0); 2]);
        let mut out = Parts::default();
        assert_eq!(looks.ask(Group::Marks, &mut out, |l, o| l.mark(MarkInfo::Selected, o)), None);
        assert!(looks.ground().is_none());
    }

    #[test]
    fn time() {
        let m = Moment { time: 1000, x: 0, y: 0 };
        assert_eq!(m.frame(8, 800, 0), 2);
        assert_eq!(m.frame(8, 800, 7), 1);
        assert_eq!(m.frame(0, 0, 3), 0);
        assert_eq!(Progress::new(500, 1000).step(8), 4);
        assert_eq!(Progress::new(1000, 1000).step(8), 7);
        assert_eq!(Progress::new(5, 0).step(3), 2);
    }

    #[test]
    fn doors() {
        assert_eq!(Door::OnWay { y: 14.0 }.place([28.0, 28.0]), [14.0, 14.0]);
        assert_eq!(Door::OnWay { y: 14.0 }.place([28.0, 0.0]), [0.0, 14.0]);
        assert_eq!(Door::At([3.0, 4.0]).place([28.0, 28.0]), [3.0, 4.0]);
    }
}
